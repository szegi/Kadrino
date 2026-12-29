//! Fetches the given address and shows the server's answer. Source diagnostics.
fn main() {
    for u in std::env::args().skip(1) {
        let a: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .user_agent("Kadrino/0.1.0 (desktop comic editor)")
            .build()
            .into();
        match a.get(&u).call() {
            Ok(mut r) => {
                println!("{} {:?}", r.status(), r.headers());
                let v = r
                    .body_mut()
                    .with_config()
                    .limit(1 << 28)
                    .read_to_vec()
                    .unwrap_or_default();
                println!(
                    "{} B: {}",
                    v.len(),
                    String::from_utf8_lossy(&v[..v.len().min(6000)])
                );
            }
            Err(e) => println!("{e}"),
        }
    }
}
