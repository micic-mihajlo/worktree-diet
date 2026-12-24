//! Runs build/worktree-diet from an unrelated directory over a real socket and checks what unit tests can't:
//! the page is embedded and complete, its own types read the API, and moves need the token. `make smoke`.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};

use crate::fixtures::DAY;
use crate::model::{Totals, verdict};
use crate::page::MoveTarget;
use crate::report::{MUTATION_TOKEN_HEADER, MoveRequest, Refused, Reply};

struct Server {
    process: Child,
    url: String,
}

impl Server {
    fn start() -> Self {
        let mut process = Command::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../build/worktree-diet"))
            .args(["--demo", "--no-open"])
            .current_dir(std::env::temp_dir())
            .stdout(Stdio::piped())
            .spawn()
            .expect("build/worktree-diet runs");
        let mut line = String::new();
        BufReader::new(process.stdout.take().unwrap()).read_line(&mut line).unwrap();
        let url = line.split_whitespace().last().expect("the server prints its address").to_owned();
        Self { process, url }
    }

    /// Sends a request with curl and returns the status, content type and body.
    fn request(&self, path: &str, args: &[&str]) -> (u16, String, Vec<u8>) {
        let mut output = Command::new("curl")
            .args(["--silent", "--show-error", "--compressed", "--write-out", "\n%{http_code} %{content_type}"])
            .args(args)
            .arg(format!("{}{path}", self.url))
            .output()
            .expect("curl runs")
            .stdout;
        let end = output.iter().rposition(|&byte| byte == b'\n').expect("curl got a response");
        let trailer = String::from_utf8(output.split_off(end)).unwrap();
        let (status, content_type) = trailer.trim().split_once(' ').unwrap();
        (status.parse().unwrap(), content_type.to_owned(), output)
    }

    fn move_to_trash(&self, token: &str, target: &MoveTarget) -> (u16, Vec<u8>) {
        let request = MoveRequest { worktree_path: &target.path, directories: &target.directories };
        let (header, body) = (format!("{MUTATION_TOKEN_HEADER}: {token}"), serde_json::to_string(&request).unwrap());
        let (status, _, body) = self.request("/api/move-to-trash", &["--header", &header, "--json", &body]);
        (status, body)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

#[test]
#[ignore = "needs build/worktree-diet; run `make smoke`"]
fn the_executable_serves_the_page_and_its_api() {
    let server = Server::start();

    let (status, content_type, html) = server.request("/", &[]);
    assert_eq!((status, content_type.as_str()), (200, "text/html; charset=utf-8"));
    let html = String::from_utf8(html).unwrap();
    assert!(!html.contains("http://") || html.contains("http://www.w3.org"), "the page loads nothing from elsewhere");
    let (_, _, script) = server.request("/app.js", &[]);
    let script = String::from_utf8(script).unwrap();
    let imports: Vec<&str> = script.split(" from './").skip(1).filter_map(|rest| rest.split('\'').next()).collect();
    assert!(!imports.is_empty());
    let fonts = ["fonts/Geist-Variable.woff2", "fonts/GeistMono-Variable.woff2", "fonts/GeistPixel-Square.woff2"];
    for file in imports.into_iter().chain(fonts) {
        assert_eq!(server.request(&format!("/{file}"), &[]).0, 200, "{file} is embedded");
    }
    // The fonts' license has to travel with every copy of them.
    let (status, content_type, license) = server.request("/fonts/LICENSE.txt", &[]);
    assert_eq!((status, content_type.as_str()), (200, "text/plain; charset=utf-8"));
    assert!(String::from_utf8(license).unwrap().contains("SIL OPEN FONT LICENSE"));
    let (_, content_type, wasm) = server.request("/app_bg.wasm", &[]);
    assert_eq!((content_type.as_str(), &wasm[..4]), ("application/wasm", b"\0asm".as_slice()));

    let (status, _, body) = server.request("/api/report", &[]);
    assert_eq!(status, 200);
    let scanned: Reply = serde_json::from_slice(&body).expect("the page can read the report");
    let totals = Totals::of(&scanned.report.worktrees);
    assert!(totals.count.iter().all(|&count| count > 0), "the demo shows every state");
    assert_eq!(totals.bytes.iter().sum::<u64>(), scanned.report.generated_allocated_bytes);
    let idle = scanned.report.worktrees.iter().find(|worktree| worktree.activity.state as usize == 0).unwrap();
    let days = (scanned.report.scanned_at - idle.last_commit_at.unwrap()) / DAY;
    assert!(verdict(idle, scanned.report.scanned_at).contains(&format!("{days} days")));

    let target = MoveTarget {
        path: idle.path.clone(),
        branch: idle.branch.clone(),
        directories: idle.generated_directories.iter().map(|directory| directory.path.clone()).collect(),
    };
    let (status, body) = server.move_to_trash("wrong", &target);
    assert_eq!(status, 403);
    assert!(!serde_json::from_slice::<Refused>(&body).unwrap().message.is_empty());
    let (status, body) = server.move_to_trash(&scanned.mutation_token, &target);
    assert_eq!(status, 200);
    let moved: Reply = serde_json::from_slice(&body).expect("the page can read the move's outcome");
    assert_eq!(moved.result.unwrap().moved.len(), target.directories.len());
    let freed = scanned.report.generated_allocated_bytes - moved.report.generated_allocated_bytes;
    assert_eq!(freed, idle.generated_allocated_bytes);
}
