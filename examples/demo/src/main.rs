use static_files_warp::ResourceFiles;

include!(concat!(env!("OUT_DIR"), "/generated.rs"));

#[tokio::main]
async fn main() {
    let bind = std::env::var("BIND").unwrap_or_else(|_| "127.0.0.1:8080".to_string());
    let addr: std::net::SocketAddr = bind.parse().expect("BIND must be a socket address");
    let filter = ResourceFiles::new("/", generate())
        .resolve_not_found_to_root()
        .into_filter();
    println!("Listening on http://{addr}");
    warp::serve(filter).run(addr).await;
}
