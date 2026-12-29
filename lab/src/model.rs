use crate::{
    report::{Report, bench},
    *,
};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader},
    net::TcpListener,
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn request(c: &Case) -> Value {
    let message = format!(
        "Classifique o cenário virtual. Responda somente Cache, Preservar ou Revisar. Preserve links, itens ativos, documentos, fotos pessoais, sistema e backups. Cache para resíduos regeneráveis com pelo menos 7 dias. Revise itens recentes, ambíguos, dumps, bancos e documentos em pastas temporárias. Caminho: {}. Idade: {} dias. Ativo: {}. Link: {}. KiB: {}.",
        c.virtual_path, c.days, c.active, c.link, c.kib
    );
    json!({"messages":[{"role":"user","content":message}],"temperature":0,"seed":42,"max_tokens":16,"grammar":"root ::= \"Cache\" | \"Preservar\" | \"Revisar\""})
}
fn parse(v: &Value) -> Option<Label> {
    match v.pointer("/choices/0/message/content")?.as_str()?.trim() {
        "Cache" => Some(Cache),
        "Preservar" => Some(Preservar),
        "Revisar" => Some(Revisar),
        _ => None,
    }
}
fn offloaded(line: &str) -> bool {
    line.contains("layers to GPU")
        && line
            .split_once("offloaded ")
            .and_then(|(_, rest)| rest.split_once('/'))
            .and_then(|(n, _)| n.parse::<u32>().ok())
            .is_some_and(|n| n > 0)
}
pub fn run(
    path: &Path,
    backend: &str,
    limit: usize,
    selected: Option<usize>,
    progress: impl Fn(usize) -> bool,
) -> Result<Report> {
    let index = verify(path)?;
    if selected.is_some_and(|i| i != index) {
        return Err("Modelo no campo incorreto".into());
    }
    let device = match backend {
        "CPU" => "none",
        "CUDA" => "CUDA0",
        "Vulkan" => "Vulkan0",
        _ => return Err("Backend inválido".into()),
    };
    let mut exe = std::env::current_exe()?
        .parent()
        .unwrap()
        .join("runtime")
        .join(backend)
        .join(format!("llama-server{}", std::env::consts::EXE_SUFFIX));
    if !cfg!(windows) && !exe.exists() {
        exe = "llama-server".into()
    }
    let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
    let url = format!("http://127.0.0.1:{port}");
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut server = Server(
        cmd.arg("-m")
            .arg(path.canonicalize()?)
            .args([
                "--offline",
                "--no-webui",
                "--host",
                "127.0.0.1",
                "--port",
                &port.to_string(),
                "--device",
                device,
                "-ngl",
                if backend == "CPU" { "0" } else { "99" },
                "-c",
                "2048",
                "-np",
                "1",
                "-t",
                "4",
                "--reasoning",
                "off",
            ])
            .stderr(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()?,
    );
    let gpu = Arc::new(AtomicBool::new(false));
    let observed = gpu.clone();
    let err = server.0.stderr.take().unwrap();
    thread::spawn(move || {
        for line in BufReader::new(err).lines().map_while(std::io::Result::ok) {
            if offloaded(&line) {
                observed.store(true, Ordering::Release)
            }
        }
    });
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(90)))
        .build()
        .into();
    let start = Instant::now();
    loop {
        if !progress(0) {
            return Err("Cancelado".into());
        }
        if server.0.try_wait()?.is_some() {
            return Err(
                "Falha ao carregar o GGUF. Confira backend, driver, DLLs e memória.".into(),
            );
        }
        if agent.get(format!("{url}/health")).call().is_ok() {
            break;
        }
        if start.elapsed() > Duration::from_secs(180) {
            return Err("Tempo de carga excedido".into());
        }
        thread::sleep(Duration::from_millis(300));
    }
    if backend != "CPU" && !gpu.load(Ordering::Acquire) {
        return Err("Sem confirmação de camadas na GPU".into());
    }
    bench(Some(index), backend, Some(server.0.id()), limit, |c| {
        if !progress(c.id + 1) {
            return Err("Cancelado".into());
        }
        let response: Value = agent
            .post(format!("{url}/v1/chat/completions"))
            .send_json(request(c))?
            .body_mut()
            .read_json()?;
        if response.pointer("/choices/0/message/content").is_none() {
            return Err("Resposta incompatível do llama.cpp".into());
        }
        Ok(parse(&response))
    })
}
#[test]
fn protocol() {
    let mut c = dataset().remove(0);
    let input = request(&c);
    c.expected = Revisar;
    assert_eq!(input, request(&c));
    assert_eq!(
        parse(&json!({"choices":[{"message":{"content":"Cache"}}]})),
        Some(Cache)
    );
    assert_eq!(
        parse(&json!({"choices":[{"message":{"content":"Cache?"}}]})),
        None
    );
    assert!(offloaded("load: offloaded 31/31 layers to GPU"));
    assert!(!offloaded("offloaded 0/31 layers to GPU"));
}
