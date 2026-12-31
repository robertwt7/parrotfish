//! The models, what computer each needs, and how to get them.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::engines::Card;
use crate::{Result, Stop};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Job {
    Speech,
    Translation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Family {
    Whisper,
    Parakeet,
    Hymt,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Model {
    pub id: &'static str,
    pub job: Job,
    pub family: Family,
    pub name: &'static str,
    pub maker: &'static str,
    pub license: &'static str,
    /// What it's good at, in a sentence or two.
    pub about: &'static str,
    /// The page of the model, for people who want to know more.
    pub page: &'static str,
    #[serde(skip)]
    pub url: &'static str,
    #[serde(skip)]
    pub sha256: &'static str,
    /// Of the download, in bytes.
    pub size: u64,
    /// What it takes of a graphics card's memory while it works, in MB. Measured on an RTX 3080
    /// under Windows, except for the 30B.
    pub memory: u64,
    /// The smallest graphics card to buy for it, in GB. A screen and a browser need some too.
    pub card: u64,
    /// The parts of the model that know when a word is said. Whisper only.
    #[serde(skip)]
    pub heads: Option<&'static str>,
}

macro_rules! whisper {
    ($file:literal) => {
        concat!("https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/", $file)
    };
}

pub const MODELS: &[Model] = &[
    Model {
        id: "whisper-turbo",
        job: Job::Speech,
        family: Family::Whisper,
        name: "Whisper large-v3 turbo",
        maker: "OpenAI",
        license: "MIT",
        about: "Hears 99 languages, and is nearly as good as the largest Whisper in a fraction of the time. The one to begin with.",
        page: "https://huggingface.co/openai/whisper-large-v3-turbo",
        url: whisper!("ggml-large-v3-turbo-q5_0.bin"),
        sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
        size: 574_041_195,
        memory: 1_170,
        card: 4,
        heads: Some("large.v3.turbo"),
    },
    Model {
        id: "parakeet",
        job: Job::Speech,
        family: Family::Parakeet,
        name: "Parakeet TDT 0.6B v3",
        maker: "NVIDIA",
        license: "CC BY 4.0",
        about: "The fastest, and the most exact about when a word is said. Hears 25 European languages, and nothing else.",
        page: "https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3",
        url: "https://huggingface.co/ggml-org/parakeet-GGUF/resolve/35156454d1a39de06863303dd209fd2bed6ee079/ggml-parakeet-tdt-0.6b-v3-q8_0.bin",
        sha256: "4d64e9e96c2792186d072fde0034df0ad670cf680a2f53069052ead827fd600e",
        size: 668_757_119,
        memory: 910,
        card: 4,
        heads: None,
    },
    Model {
        id: "whisper-large",
        job: Job::Speech,
        family: Family::Whisper,
        name: "Whisper large-v3",
        maker: "OpenAI",
        license: "MIT",
        about: "The largest Whisper. In our test film it heard a little more than turbo, in twice the time. Try it when turbo misses things.",
        page: "https://huggingface.co/openai/whisper-large-v3",
        url: whisper!("ggml-large-v3-q5_0.bin"),
        sha256: "d75795ecff3f83b5faa89d1900604ad8c780abd5739fae406de19f23ecd98ad1",
        size: 1_081_140_203,
        memory: 2_810,
        card: 6,
        heads: Some("large.v3"),
    },
    Model {
        id: "whisper-small",
        job: Job::Speech,
        family: Family::Whisper,
        name: "Whisper small",
        maker: "OpenAI",
        license: "MIT",
        about: "For a computer without a graphics card. Makes more mistakes, most of all when it's noisy.",
        page: "https://huggingface.co/openai/whisper-small",
        url: whisper!("ggml-small-q5_1.bin"),
        sha256: "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb",
        size: 190_085_487,
        memory: 790,
        card: 2,
        heads: Some("small"),
    },
    Model {
        id: "hymt-7b",
        job: Job::Translation,
        family: Family::Hymt,
        name: "Hy-MT3 7B",
        maker: "Tencent",
        license: "Apache 2.0",
        about: "Translates between 102 languages, and sounds like people talking. The one to begin with if your graphics card has 8 GB.",
        page: "https://huggingface.co/tencent/Hy-MT3-7B",
        url: "https://huggingface.co/tencent/Hy-MT3-7B-GGUF/resolve/4447cb3fa166b0a9b7219fe942a7fa979ac46423/Hy-MT3-7B-Q4_K_M.gguf",
        sha256: "e08a5098918c6615e1a84fbe714637237bfdc832e17761bdde4bb65878eb17c9",
        size: 5_145_531_232,
        memory: 6_620,
        card: 8,
        heads: None,
    },
    Model {
        id: "hymt-1.8b",
        job: Job::Translation,
        family: Family::Hymt,
        name: "Hy-MT3 1.8B",
        maker: "Tencent",
        license: "Apache 2.0",
        about: "The same languages for a smaller computer. Good at plain sentences, and stiffer with jokes and slang.",
        page: "https://huggingface.co/tencent/Hy-MT3-1.8B",
        url: "https://huggingface.co/tencent/Hy-MT3-1.8B-GGUF/resolve/02969629feae5b30a9c084179517a5de188f8862/Hy-MT3-1.8B-Q4_K_M.gguf",
        sha256: "bae6e591103654ff43ef0de7d1492f6e6df1f955505f6bb2cc52e86fc399a942",
        size: 1_348_432_160,
        memory: 2_150,
        card: 4,
        heads: None,
    },
    Model {
        id: "hymt-30b",
        job: Job::Translation,
        family: Family::Hymt,
        name: "Hy-MT3 30B",
        maker: "Tencent",
        license: "Apache 2.0",
        about: "The largest, for a graphics card with 24 GB or a Mac with 32 GB. The best of the three by its maker's own tests.",
        page: "https://huggingface.co/tencent/Hy-MT3-30B-A3B",
        url: "https://huggingface.co/tencent/Hy-MT3-30B-A3B-GGUF/resolve/f42e8581c94e4d1b2259d6171fa199a7fae56edd/Hy-MT3-30B-A3B-Q4_K_M.gguf",
        sha256: "6e301af0e6d374ff16953dd61665c53e2993ef0b439e2d5ee28f1b6f6570bfea",
        size: 19_502_694_048,
        memory: 21_000,
        card: 24,
        heads: None,
    },
];

pub fn find(id: &str) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.id == id)
}

/// How a model would do on this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    /// All of it goes on the graphics card.
    Good,
    /// It works, partly or all on the processor. That can take longer than the film.
    Slow,
    /// There isn't enough memory for it.
    No,
}

/// `memory` is that of the computer, in bytes.
pub fn fit(model: &Model, card: Option<&Card>, memory: u64) -> Fit {
    if card.is_some_and(|c| fits_on(model, c)) {
        // The graphics inside a processor share its slow memory. A Mac's are made for this.
        let weak = card.is_some_and(|c| c.shared) && !cfg!(target_os = "macos");
        return if weak && model.size > 1_000_000_000 { Fit::Slow } else { Fit::Good };
    }
    // The rest of the computer needs some as well.
    if memory > model.size * 5 / 4 + 4_000_000_000 { Fit::Slow } else { Fit::No }
}

/// Whether all of a model goes on a graphics card.
pub fn fits_on(model: &Model, card: &Card) -> bool {
    // Cards say a little less than what's on the box, and the screen takes some of it.
    let spare = if card.shared { 0 } else { 900 };
    card.total / 1_048_576 >= model.memory + spare
}

/// The models to begin with on this computer.
pub fn recommended(card: Option<&Card>, memory: u64) -> (&'static str, &'static str) {
    let first = |ids: &[&'static str]| {
        let good = ids.iter().find(|id| find(id).is_some_and(|m| fit(m, card, memory) == Fit::Good));
        good.copied().unwrap_or(ids[ids.len() - 1])
    };
    (first(&["whisper-turbo", "whisper-small"]), first(&["hymt-7b", "hymt-1.8b"]))
}

impl Model {
    pub fn file(&self, folder: &Path) -> PathBuf {
        folder.join(self.url.rsplit('/').next().unwrap_or(self.id))
    }

    /// It's only given this name when it was complete and right.
    pub fn is_here(&self, folder: &Path) -> bool {
        std::fs::metadata(self.file(folder)).is_ok_and(|m| m.len() == self.size)
    }

    fn part(&self, folder: &Path) -> PathBuf {
        let mut name = self.file(folder).into_os_string();
        name.push(".part");
        name.into()
    }

    pub fn remove(&self, folder: &Path) -> Result<()> {
        let _ = std::fs::remove_file(self.part(folder));
        match std::fs::remove_file(self.file(folder)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("{} could not be removed: {e}", self.name))
            }
            _ => Ok(()),
        }
    }

    /// Goes on where an earlier download stopped.
    pub fn download(&self, folder: &Path, stop: &Stop, progress: &dyn Fn(u64)) -> Result<()> {
        fetch(self.url, self.size, self.sha256, &self.part(folder), stop, progress)?;
        std::fs::rename(self.part(folder), self.file(folder)).map_err(|e| format!("The model could not be saved: {e}"))
    }
}

/// Takes the models along to another folder.
pub fn relocate(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to).map_err(|e| format!("This folder can't be used: {e}"))?;
    for model in MODELS.iter().filter(|m| m.is_here(from) && !m.is_here(to)) {
        let (old, new) = (model.file(from), model.file(to));
        if std::fs::rename(&old, &new).is_ok() {
            continue;
        }
        // Another disk. Under another name until it's whole.
        let part = model.part(to);
        let copied = std::fs::copy(&old, &part).and_then(|_| std::fs::rename(&part, &new));
        if let Err(e) = copied {
            let _ = std::fs::remove_file(&part);
            return Err(format!("{} could not be moved: {e}", model.name));
        }
        let _ = std::fs::remove_file(&old);
    }
    Ok(())
}

pub fn space(folder: &Path) -> Option<u64> {
    // The folder may not have been made yet.
    folder.ancestors().find(|f| f.exists()).and_then(|f| fs4::available_space(f).ok())
}

fn fetch(url: &str, size: u64, sha256: &str, part: &Path, stop: &Stop, progress: &dyn Fn(u64)) -> Result<()> {
    let folder = part.parent().ok_or("There is no folder for models.")?;
    std::fs::create_dir_all(folder).map_err(|e| format!("The folder for models could not be made: {e}"))?;
    let disk = |e: std::io::Error| format!("The model could not be written: {e}");
    let mut file = File::options().create(true).truncate(false).read(true).write(true).open(part).map_err(disk)?;

    // What's there already is read again, because the check is over the whole file.
    let mut sum = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    let mut have = 0;
    loop {
        stop.check()?;
        let n = file.read(&mut buffer).map_err(disk)?;
        if n == 0 {
            break;
        }
        sum.update(&buffer[..n]);
        have += n as u64;
    }
    if have > size {
        have = 0;
        sum = Sha256::new();
        file.set_len(0).map_err(disk)?;
    }
    let space = space(folder).unwrap_or(u64::MAX);
    if space < size - have + 500_000_000 {
        return Err(format!(
            "There isn't enough room on the disk. This needs {:.1} GB and {:.1} GB is free. You can choose another folder for models.",
            (size - have) as f64 / 1e9,
            space as f64 / 1e9
        ));
    }

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        .user_agent("parrotfish")
        .build()
        .into();
    let mut tries = 0;
    let mut told = Instant::now();
    while have < size {
        stop.check()?;
        let went = (|| -> std::result::Result<(), String> {
            let answer = agent.get(url).header("Range", &format!("bytes={have}-")).call().map_err(|e| e.to_string())?;
            if answer.status() == 200 && have > 0 {
                // This server only sends whole files.
                have = 0;
                sum = Sha256::new();
                file.set_len(0).map_err(disk)?;
            }
            file.seek(SeekFrom::Start(have)).map_err(disk)?;
            let mut from = answer.into_body().into_reader();
            loop {
                stop.check()?;
                let n = from.read(&mut buffer).map_err(|e| e.to_string())?;
                if n == 0 {
                    return Ok(());
                }
                file.write_all(&buffer[..n]).map_err(disk)?;
                sum.update(&buffer[..n]);
                have += n as u64;
                tries = 0;
                if told.elapsed() > Duration::from_millis(200) {
                    told = Instant::now();
                    progress(have);
                }
            }
        })();
        stop.check()?;
        if have >= size {
            break;
        }
        tries += 1;
        if tries > 5 {
            let why = went.err().unwrap_or_else(|| "the connection was closed".into());
            return Err(format!("The download stopped: {why}. Try again, and it goes on where it was."));
        }
        std::thread::sleep(Duration::from_secs(1 << tries.min(4)));
    }
    progress(have);
    file.sync_all().map_err(disk)?;
    drop(file);
    let got: String = sum.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if have != size || got != sha256 {
        let _ = std::fs::remove_file(part);
        return Err("The download was damaged on the way, so it was thrown away. Please try again.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::Mutex;

    fn card(gb: f64, shared: bool) -> Card {
        let total = (gb * 1_073_741_824.0) as u64;
        Card { id: 0, key: "Vulkan0".into(), name: "Test".into(), shared, total, free: total }
    }

    #[test]
    fn every_model_is_pinned() {
        for model in MODELS {
            assert_eq!(model.sha256.len(), 64, "{}", model.id);
            let revision = model.url.split("/resolve/").nth(1).unwrap().split('/').next().unwrap();
            assert!(revision.len() == 40 && revision.chars().all(|c| c.is_ascii_hexdigit()), "{}", model.id);
            assert_eq!(model.heads.is_some(), model.family == Family::Whisper);
        }
    }

    #[test]
    fn the_card_that_is_named_is_enough() {
        for model in MODELS {
            // An 8 GB card reports a little less than that.
            assert!(fits_on(model, &card(model.card as f64 * 0.97, false)), "{}", model.id);
        }
    }

    #[test]
    fn recommends_what_runs_here() {
        let gb = 1_000_000_000;
        assert_eq!(recommended(Some(&card(10.0, false)), 32 * gb), ("whisper-turbo", "hymt-7b"));
        assert_eq!(recommended(Some(&card(4.0, false)), 16 * gb), ("whisper-turbo", "hymt-1.8b"));
        assert_eq!(recommended(None, 16 * gb), ("whisper-small", "hymt-1.8b"));
        let big = find("hymt-30b").unwrap();
        assert_eq!(fit(big, Some(&card(10.0, false)), 64 * gb), Fit::Slow);
        assert_eq!(fit(big, Some(&card(10.0, false)), 16 * gb), Fit::No);
        assert_eq!(fit(big, Some(&card(24.0, false)), 16 * gb), Fit::Good);
    }

    /// A server that hangs up in the middle of its first answer.
    fn flaky(content: &'static [u8]) -> (String, std::sync::Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/model.bin", listener.local_addr().unwrap());
        let asked = std::sync::Arc::new(Mutex::new(Vec::new()));
        let log = asked.clone();
        std::thread::spawn(move || {
            for (i, stream) in listener.incoming().enumerate() {
                let mut stream = stream.unwrap();
                let mut request = [0; 2048];
                let n = stream.read(&mut request).unwrap();
                let request = String::from_utf8_lossy(&request[..n]).to_lowercase();
                let range = request.lines().find(|l| l.starts_with("range:")).unwrap_or("").to_string();
                let from: usize = range.split("bytes=").nth(1).map_or(0, |r| r.trim_end_matches('-').parse().unwrap());
                log.lock().unwrap().push(range);
                let rest = &content[from..];
                let _ = write!(stream, "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\n\r\n", rest.len());
                let _ = stream.write_all(if i == 0 { &rest[..rest.len() / 2] } else { rest });
            }
        });
        (url, asked)
    }

    const CONTENT: &[u8] = b"a model is only a very long list of numbers";

    fn sum(content: &[u8]) -> String {
        Sha256::digest(content).iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn a_download_goes_on_where_it_stopped() {
        let (url, asked) = flaky(CONTENT);
        let part = std::env::temp_dir().join(format!("parrotfish-{}-a.part", std::process::id()));
        fetch(&url, CONTENT.len() as u64, &sum(CONTENT), &part, &Stop::default(), &|_| {}).unwrap();
        assert_eq!(std::fs::read(&part).unwrap(), CONTENT);
        assert_eq!(*asked.lock().unwrap(), ["range: bytes=0-", "range: bytes=21-"]);
        std::fs::remove_file(part).unwrap();
    }

    #[test]
    fn a_wrong_file_is_thrown_away() {
        let (url, _) = flaky(CONTENT);
        let part = std::env::temp_dir().join(format!("parrotfish-{}-b.part", std::process::id()));
        let result = fetch(&url, CONTENT.len() as u64, &sum(b"another"), &part, &Stop::default(), &|_| {});
        assert!(result.unwrap_err().contains("damaged"));
        assert!(!part.exists());
    }
}
