//! Finds and downloads one file the same way the program does. Source diagnostics.
use kadrino::{online::*, render::Store};
use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    // The second word picks the source: commons, openclipart, svgrepo…
    let source = a
        .get(1)
        .and_then(|k| SOURCES.iter().find(|s| s.key == k))
        .map_or(Source::Commons, |s| s.source);
    let q = Query {
        text: a[0].clone(),
        source,
        media: Media::Any,
        look: source.looks().first().map_or(Look::Any, |l| l.0),
        public_domain: false,
        page: 0,
    };
    let t = Instant::now();
    let r = match search(&q) {
        Ok(r) => r,
        Err(e) => return println!("search: {e:#}"),
    };
    println!("search {:?}, {} results", t.elapsed(), r.hits.len());
    let Some(h) = r
        .hits
        .iter()
        .find(|h| a.get(2).is_none_or(|t| h.title.contains(t)))
    else {
        return println!("no such title");
    };
    println!("{}", h.file);
    let t = Instant::now();
    match download(h) {
        Err(e) => println!("download {:?}: {e:#}", t.elapsed()),
        Ok(d) => {
            println!("download {:?}: {} B", t.elapsed(), d.0.len());
            let t = Instant::now();
            println!(
                "import {:?} {:?}",
                Store::default()
                    .import("t", d.0, "", "", "")
                    .map(|a| (a.ext.clone(), a.data.len()))
                    .map_err(|e| format!("{e:#}")),
                t.elapsed()
            );
        }
    }
}
