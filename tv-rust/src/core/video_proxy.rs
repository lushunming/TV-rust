//! 内置视频代理服务（多线程 Range 分片下载）。
//!
//! 移植自 `D:\ideaProjects\video_proxy_server_rust`（catvod LuProxy 的 Rust 实现）：
//! - `POST /buildUrl`：注册 `{key → (url, headers)}`
//! - `GET /proxy?key=...&threads=N`：按 key 分片并发下载并流式回传（206）
//!
//! 由 TVApp 在启动时拉起（默认端口 12345，与手机端一致；被占用时自动顺延），
//! 供爬虫宿主 / 内置播放器走加速链路使用。实际端口见 `video_proxy_base()`。

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use axum::{
    body::Body,
    extract::{Json, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Router,
};
use bytes::Bytes;
use dashmap::DashMap;
use futures_util::Stream;
use regex::Regex;
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;

use crate::core::log;

/// 默认端口（与手机端 LuProxy 一致）
pub const DEFAULT_PORT: u16 = 12345;
/// 端口顺延尝试上限，避免极端情况下死循环
const PORT_ATTEMPTS: u16 = 100;
/// 单分片大小（1MB）
const PART_SIZE: i64 = 1024 * 1024;

/// 进程级静态资源：编译期构建的正则与共享 HTTP 客户端
struct Static {
    range_re: Regex,
    content_range_re: Regex,
    http: reqwest::Client,
}

static STATIC: OnceLock<Static> = OnceLock::new();

fn static_() -> &'static Static {
    STATIC.get_or_init(|| Static {
        range_re: Regex::new(r"bytes=(\d+)-(\d*)").unwrap(),
        content_range_re: Regex::new(r"bytes \d+-\d+/(\d+)").unwrap(),
        http: reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .pool_idle_timeout(Duration::from_secs(90))
            .pool_max_idle_per_host(32)
            .connect_timeout(Duration::from_secs(10))
            .tcp_keepalive(Duration::from_secs(30))
            .build()
            .expect("video proxy HTTP client"),
    })
}

#[derive(Clone)]
struct AppState {
    url_map: Arc<DashMap<String, String>>,
    header_map: Arc<DashMap<String, HashMap<String, String>>>,
    cancel_map: Arc<DashMap<String, Arc<AtomicBool>>>,
    config: Arc<Mutex<Config>>,
}

struct Config {
    port: u16,
    thread_num: usize,
}

#[derive(Serialize, Deserialize, Debug)]
struct Request {
    url: String,
    headers: HashMap<String, String>,
    key: String,
}

/// 视频代理服务句柄：持有独立 tokio 运行时，Drop 时关闭服务
pub struct VideoProxy {
    rt: Option<tokio::runtime::Runtime>,
    port: Arc<AtomicU16>,
}

impl VideoProxy {
    /// 启动服务（异步监听在独立运行时里），失败返回 None
    pub fn start(default_port: u16) -> Option<Self> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .ok()?;
        let port = Arc::new(AtomicU16::new(0));
        let port_for_task = Arc::clone(&port);

        rt.spawn(async move {
            let state = AppState {
                url_map: Arc::new(DashMap::new()),
                header_map: Arc::new(DashMap::new()),
                cancel_map: Arc::new(DashMap::new()),
                config: Arc::new(Mutex::new(Config {
                    port: default_port,
                    thread_num: 16,
                })),
            };

            let bound = find_available_port(default_port).await;
            if bound == 0 {
                log::error("video proxy 启动失败：端口均不可用");
                return;
            }
            port_for_task.store(bound, Ordering::Relaxed);
            log::info(format!("video proxy listening on http://127.0.0.1:{bound}"));

            let addr = SocketAddr::from(([0, 0, 0, 0], bound));
            let listener = match TcpListener::bind(addr).await {
                Ok(l) => l,
                Err(e) => {
                    log::error(format!("video proxy 监听失败: {e}"));
                    return;
                }
            };

            let app = Router::new()
                .route("/", get(root_handler))
                .route("/buildUrl", post(build_url_handler))
                .route("/proxy", get(proxy_handler))
                .with_state(state);

            if let Err(e) = axum::serve(listener, app).await {
                log::error(format!("video proxy 退出: {e}"));
            }
        });

        Some(Self {
            rt: Some(rt),
            port,
        })
    }

    /// 实际监听端口；0 表示尚未绑定完成或启动失败
    pub fn port(&self) -> u16 {
        self.port.load(Ordering::Relaxed)
    }

    /// 服务根地址（未就绪时为 None）
    pub fn base_url(&self) -> Option<String> {
        let p = self.port();
        if p == 0 {
            None
        } else {
            Some(format!("http://127.0.0.1:{p}"))
        }
    }
}

impl Drop for VideoProxy {
    fn drop(&mut self) {
        if let Some(rt) = self.rt.take() {
            rt.shutdown_timeout(Duration::from_secs(2));
        }
    }
}

async fn find_available_port(mut port: u16) -> u16 {
    // 传 0：让系统分配临时端口（测试用）
    if port == 0 {
        if let Ok(l) = TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], 0))).await {
            return l.local_addr().ok().map(|a| a.port()).unwrap_or(0);
        }
        return 0;
    }
    for _ in 0..PORT_ATTEMPTS {
        let addr = SocketAddr::from(([0, 0, 0, 0], port));
        if TcpListener::bind(addr).await.is_ok() {
            return port;
        }
        log::warn(format!("端口 {} 已被占用，尝试下一个端口...", port));
        port += 1;
    }
    0
}

async fn root_handler() -> &'static str {
    "ser200"
}

async fn build_url_handler(
    State(state): State<AppState>,
    Json(req): Json<Request>,
) -> impl IntoResponse {
    state.url_map.clear();
    state.header_map.clear();
    state.url_map.insert(req.key.clone(), req.url);
    state.header_map.insert(req.key, req.headers);
    log::info(format!("video proxy 配置已更新: key={}", state.url_map.len()));
    StatusCode::OK
}

async fn proxy_handler(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let key = params.get("key").cloned().unwrap_or_default();
    let threads_param = params.get("threads").cloned().unwrap_or_default();

    // 取消同 key 的旧下载任务
    if let Some(cancel_flag) = state.cancel_map.get(&key) {
        cancel_flag.store(true, Ordering::Relaxed);
        log::info(format!("video proxy 已取消 key={} 的旧下载任务", key));
    }

    let cancel_flag = Arc::new(AtomicBool::new(false));
    state.cancel_map.insert(key.clone(), cancel_flag.clone());

    // 设置线程数
    let thread_num = {
        let mut config = state
            .config
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Ok(t) = threads_param.parse::<usize>() {
            config.thread_num = t;
        }
        config.thread_num
    };

    let url = state
        .url_map
        .get(&key)
        .map(|r| r.value().clone())
        .unwrap_or_default();
    let headers_map = state
        .header_map
        .get(&key)
        .map(|r| r.value().clone())
        .unwrap_or_default();

    log::info(format!("video proxy URL: {}", url));

    let range_header = headers
        .get("range")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
        .unwrap_or_else(|| "bytes=0-".to_string());

    let mut new_headers = headers_map.clone();
    new_headers.insert("Range".to_string(), range_header.clone());

    let (start_point, end_point) = parse_range_point(&range_header);

    let info = get_info(&url, &new_headers).await.unwrap_or_default();
    let content_length = get_content_length(&info);

    let mut final_end_point = end_point;
    if end_point == -1 {
        final_end_point = content_length - 1;
    }

    if start_point > final_end_point || content_length == 0 {
        log::warn("video proxy 无效的下载范围，跳过");
        return (StatusCode::INTERNAL_SERVER_ERROR, "Invalid range").into_response();
    }

    let content_length_value = final_end_point - start_point + 1;
    let content_range_value = format!(
        "bytes {}-{}/{}",
        start_point, final_end_point, content_length
    );

    let content_type = info
        .get("content-type")
        .cloned()
        .unwrap_or_else(|| "video/mp4".to_string());

    let mut response = Response::new(Body::from_stream(stream_proxy(
        url,
        new_headers,
        thread_num,
        start_point,
        final_end_point,
        content_length,
        cancel_flag,
    )));
    *response.status_mut() = StatusCode::PARTIAL_CONTENT;
    response
        .headers_mut()
        .insert("Connection", HeaderValue::from_static("keep-alive"));
    response
        .headers_mut()
        .insert("Access-Control-Allow-Origin", HeaderValue::from_static("*"));
    response
        .headers_mut()
        .insert(
            "Content-Type",
            HeaderValue::from_str(&content_type)
                .unwrap_or_else(|_| HeaderValue::from_static("video/mp4")),
        );
    response.headers_mut().insert(
        "Content-Length",
        HeaderValue::from_str(&content_length_value.to_string())
            .unwrap_or_else(|_| HeaderValue::from_static("0")),
    );
    response.headers_mut().insert(
        "Content-Range",
        HeaderValue::from_str(&content_range_value)
            .unwrap_or_else(|_| HeaderValue::from_static("bytes */*")),
    );

    response
}

fn stream_proxy(
    url: String,
    headers: HashMap<String, String>,
    thread_num: usize,
    start_point: i64,
    final_end_point: i64,
    content_length: i64,
    cancel_flag: Arc<AtomicBool>,
) -> impl Stream<Item = Result<Bytes, std::io::Error>> {
    async_stream::try_stream! {
        let mut current_start = start_point;
        while current_start <= final_end_point {
            if cancel_flag.load(Ordering::Relaxed) {
                log::info("video proxy 检测到取消标志，准备退出下载循环");
                break;
            }

            let mut tasks = Vec::new();
            for _ in 0..thread_num {
                if current_start > final_end_point { break; }

                let chunk_start = current_start;
                let chunk_end = std::cmp::min(current_start + PART_SIZE - 1, final_end_point);

                let url_clone = url.clone();
                let headers_clone = headers.clone();
                let cancel_clone = cancel_flag.clone();

                let task = tokio::spawn(async move {
                    if cancel_clone.load(Ordering::Relaxed) {
                        return None;
                    }
                    match get_video_stream(chunk_start, chunk_end, content_length, &url_clone, &headers_clone).await {
                        Some(data) => {
                            if cancel_clone.load(Ordering::Relaxed) {
                                return None;
                            }
                            let mut final_data = data;
                            // 只有第一个分片才需要检测/移除恶意前缀
                            if chunk_start == 0 {
                                let offset = detect_malicious_prefix(&final_data);
                                if offset > 0 {
                                    final_data = final_data.slice(offset..);
                                }
                            }
                            Some(final_data)
                        }
                        None => None,
                    }
                });

                tasks.push(task);
                current_start = chunk_end + 1;
            }

            for task in tasks {
                if cancel_flag.load(Ordering::Relaxed) {
                    log::info("video proxy 下载已取消，停止接收数据");
                    break;
                }
                match task.await {
                    Ok(Some(data)) if !data.is_empty() => {
                        yield data;
                    }
                    Ok(_) => {}
                    Err(e) => {
                        log::warn(format!("video proxy 下载任务 join 失败: {}", e));
                    }
                }
            }
        }
        log::info("video proxy 代理下载完成");
    }
}

async fn get_video_stream(
    start: i64,
    end: i64,
    content_length: i64,
    url: &str,
    headers: &HashMap<String, String>,
) -> Option<Bytes> {
    if start > content_length {
        return None;
    }

    let mut req = static_().http.get(url).header("Range", format!("bytes={}-{}", start, end));

    for (k, v) in headers {
        if !k.eq_ignore_ascii_case("range") {
            req = req.header(k, v);
        }
    }

    match req.send().await {
        Ok(resp) => resp.bytes().await.ok(),
        Err(e) => {
            log::warn(format!("video proxy 请求视频出错: {}", e));
            None
        }
    }
}

fn detect_malicious_prefix(data: &[u8]) -> usize {
    if is_valid_video_header(data) {
        return 0;
    }

    let search_limit = std::cmp::min(256, data.len());
    if search_limit < 16 {
        return 0;
    }

    for offset in 1..(search_limit - 16) {
        if is_valid_video_header(&data[offset..]) {
            log::warn(format!(
                "video proxy 发现合法视频头位于偏移 {}，疑似被插入恶意前缀！",
                offset
            ));
            return offset;
        }
    }
    0
}

fn is_valid_video_header(data: &[u8]) -> bool {
    if data.len() < 8 {
        return false;
    }

    if data[4] == b'f' && data[5] == b't' && data[6] == b'y' && data[7] == b'p' {
        let size = ((data[0] as u64) << 24)
            | ((data[1] as u64) << 16)
            | ((data[2] as u64) << 8)
            | (data[3] as u64);
        if size >= 8 && size <= 0x100000 {
            return true;
        }
    }

    if data.len() >= 4 && &data[0..4] == b"RIFF" {
        return true;
    }

    if data[0] == 0x1A && data[1] == 0x45 && data[2] == 0xDF && data[3] == 0xA3 {
        return true;
    }

    if data.len() >= 4 && &data[0..3] == b"FLV" && data[3] == 0x01 {
        return true;
    }

    false
}

fn parse_range_point(range_header: &str) -> (i64, i64) {
    if let Some(caps) = static_().range_re.captures(range_header) {
        let start = caps
            .get(1)
            .map_or(0, |m| m.as_str().parse().unwrap_or(0));
        let end = caps.get(2).map_or(-1, |m| {
            if m.as_str().is_empty() {
                -1
            } else {
                m.as_str().parse().unwrap_or(-1)
            }
        });
        return (start, end);
    }
    (0, -1)
}

async fn get_info(
    url: &str,
    headers: &HashMap<String, String>,
) -> Option<HashMap<String, String>> {
    let mut req = static_().http.get(url).header("Range", "bytes=0-0");
    for (k, v) in headers {
        if !k.eq_ignore_ascii_case("range") {
            req = req.header(k, v);
        }
    }
    if let Ok(resp) = req.send().await {
        let mut info = HashMap::new();
        for (k, v) in resp.headers().iter() {
            if let Ok(val_str) = v.to_str() {
                info.insert(k.to_string(), val_str.to_string());
            }
        }
        return Some(info);
    }
    None
}

fn get_content_length(info: &HashMap<String, String>) -> i64 {
    if let Some(content_range) = info.get("content-range") {
        if let Some(caps) = static_().content_range_re.captures(content_range) {
            if let Some(total_match) = caps.get(1) {
                return total_match.as_str().parse().unwrap_or(0);
            }
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 冒烟测试：服务能绑定端口、`/` 与 `/buildUrl` 可达（/proxy 需真实视频地址，由集成环境验证）。
    /// 注意：VideoProxy 持有独立运行时，必须在普通线程（非 async 上下文）中持有与释放。
    #[test]
    fn proxy_starts_and_serves() {
        std::thread::Builder::new()
            .name("video-proxy-test".into())
            .spawn(|| {
                let proxy = VideoProxy::start(0).expect("video proxy should start");
                // 端口 0 表示让系统分配，避免测试环境与本机 12345 冲突
                let client = reqwest::blocking::Client::new();

                // 服务在独立运行时里异步绑定，轮询等待就绪
                let mut root = String::new();
                for _ in 0..100 {
                    if let Some(base) = proxy.base_url() {
                        if let Ok(r) = client.get(format!("{base}/")).send() {
                            if r.status().is_success() {
                                root = r.text().unwrap();
                                break;
                            }
                        }
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                assert_eq!(root, "ser200");

                let resp = client
                    .post(format!("{}/buildUrl", proxy.base_url().unwrap_or_default()))
                    .json(&serde_json::json!({
                        "key": "test",
                        "url": "http://127.0.0.1:1/never-used.mp4",
                        "headers": {}
                    }))
                    .send()
                    .unwrap();
                assert_eq!(resp.status(), StatusCode::OK);
            })
            .unwrap()
            .join()
            .unwrap();
    }
}