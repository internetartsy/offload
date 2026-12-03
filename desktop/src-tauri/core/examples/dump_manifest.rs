//! Print every decoded file as one JSON line, for comparing with the Python decoder:
//!     cargo run --example dump_manifest -- <capture.bin>
fn main() {
    let path = std::env::args().nth(1).expect("usage: dump_manifest <capture.bin>");
    let raw = std::fs::read(&path).expect("read capture");
    let data = offload_core::camera::manifest::reassemble(&raw, None);
    for f in offload_core::camera::manifest::decode(&data) {
        let mut info = serde_json::to_value(f.info()).unwrap();
        info["proxy_ext"] = serde_json::json!(f.proxy_ext);
        println!("{}", serde_json::to_string(&info).unwrap());
    }
}
