//! From "this file imports haystack.core" to the file that is meant, by the rules of each language, as far as names go.

use super::scan::{Import, Lang, Scan};
use std::collections::{HashMap, HashSet};

pub struct File {
    /// From the folder that is mapped, with `/`.
    pub path: String,
    pub lang: Lang,
    pub tongue: &'static str,
    pub scan: Scan,
}

/// What a Cargo.toml, package.json, go.mod and so on say.
#[derive(Clone, Debug, Default)]
pub struct Manifest {
    pub dir: String,
    pub file: String,
    pub name: String,
    pub about: String,
    /// Programs it makes: the name, and the file it starts in when it says so.
    pub bins: Vec<(String, String)>,
    /// Short names for folders, from a tsconfig: "@/*" for "src/*".
    pub paths: Vec<(String, String)>,
    /// Services it starts next to the program, from a compose file, and libraries it asks for.
    pub needs: Vec<String>,
}

pub struct Service {
    pub name: &'static str,
    pub stores: bool,
    words: &'static [&'static str],
}

const fn service(name: &'static str, stores: bool, words: &'static [&'static str]) -> Service {
    Service { name, stores, words }
}

/// The few outside things worth a box: where data lives, and who else is called.
const SERVICES: &[Service] = &[
    service("Postgres", true, &["psycopg", "psycopg2", "asyncpg", "pg", "postgres", "tokio_postgres", "pgvector", "github.com/lib/pq", "github.com/jackc/pgx", "org.postgresql", "@neondatabase/serverless"]),
    service("MySQL", true, &["mysql", "mysql2", "pymysql", "MySQLdb", "mysql_async", "github.com/go-sql-driver/mysql", "com.mysql", "mariadb"]),
    service("SQLite", true, &["sqlite3", "better-sqlite3", "rusqlite", "node:sqlite", "bun:sqlite", "aiosqlite", "github.com/mattn/go-sqlite3", "modernc.org/sqlite", "sqlite3.h", "GRDB"]),
    service("Redis", true, &["redis", "ioredis", "github.com/redis/go-redis", "github.com/go-redis/redis", "redis.clients.jedis", "io.lettuce"]),
    service("MongoDB", true, &["pymongo", "mongodb", "mongoose", "motor", "go.mongodb.org/mongo-driver", "com.mongodb"]),
    service("Elasticsearch", true, &["elasticsearch", "@elastic/elasticsearch", "elasticsearch_dsl", "co.elastic", "github.com/elastic/go-elasticsearch"]),
    service("OpenSearch", true, &["opensearchpy", "@opensearch-project/opensearch"]),
    service("Cassandra", true, &["cassandra", "cassandra-driver", "github.com/gocql/gocql"]),
    service("InfluxDB", true, &["influxdb", "influxdb_client", "influxdb_client_3", "influxdb3"]),
    service("CouchDB", true, &["couchdb", "pycouchdb", "nano"]),
    service("DuckDB", true, &["duckdb", "@duckdb/node-api", "@duckdb/duckdb-wasm"]),
    service("ClickHouse", true, &["clickhouse_driver", "clickhouse_connect", "@clickhouse/client", "clickhouse"]),
    service("TimescaleDB", true, &["timescaledb"]),
    service("Qdrant", true, &["qdrant_client", "@qdrant/js-client-rest"]),
    service("Pinecone", true, &["pinecone", "@pinecone-database/pinecone"]),
    service("Weaviate", true, &["weaviate"]),
    service("Chroma", true, &["chromadb"]),
    service("Kafka", false, &["kafka", "confluent_kafka", "kafkajs", "rdkafka", "github.com/segmentio/kafka-go", "org.apache.kafka", "aiokafka"]),
    service("RabbitMQ", false, &["pika", "amqplib", "lapin", "aio_pika", "github.com/rabbitmq/amqp091-go"]),
    service("NATS", false, &["nats", "async_nats", "github.com/nats-io/nats.go"]),
    service("ZeroMQ", false, &["zmq", "zeromq"]),
    service("MQTT", false, &["paho", "mqtt", "rumqttc", "aiomqtt"]),
    service("Prometheus", false, &["prometheus_client", "prom-client", "prometheus", "github.com/prometheus/client_golang"]),
    service("StatsD", false, &["statsd", "node-statsd"]),
    service("Graphite", false, &["graphitesend"]),
    service("S3", true, &["@aws-sdk/client-s3", "aws_sdk_s3", "s3fs", "github.com/aws/aws-sdk-go-v2/service/s3", "minio"]),
    service("AWS", false, &["boto3", "botocore", "aioboto3", "aws-sdk", "@aws-sdk", "aws_config", "github.com/aws", "software.amazon.awssdk", "com.amazonaws"]),
    service("Google Cloud", false, &["google.cloud", "@google-cloud", "cloud.google.com/go", "com.google.cloud"]),
    service("Azure", false, &["azure", "@azure", "github.com/Azure", "com.azure"]),
    service("Firebase", true, &["firebase", "firebase_admin", "firebase-admin", "FirebaseFirestore", "FirebaseAuth"]),
    service("Supabase", true, &["@supabase", "supabase"]),
    service("Stripe", false, &["stripe", "@stripe", "github.com/stripe/stripe-go", "com.stripe", "Stripe"]),
    service("Twilio", false, &["twilio"]),
    service("SendGrid", false, &["sendgrid", "@sendgrid"]),
    service("OpenAI", false, &["openai", "async_openai", "@ai-sdk/openai", "github.com/sashabaranov/go-openai"]),
    service("Anthropic", false, &["anthropic", "@anthropic-ai", "@ai-sdk/anthropic"]),
    service("Gemini", false, &["google.genai", "google.generativeai", "@google/genai", "@google/generative-ai"]),
    service("Hugging Face", false, &["huggingface_hub", "hf_hub", "@huggingface"]),
    service("Ollama", false, &["ollama"]),
    service("Slack", false, &["slack_sdk", "@slack", "slack_bolt"]),
    service("GitHub", false, &["octokit", "@octokit", "octocrab", "github.com/google/go-github"]),
    service("Docker", false, &["docker", "dockerode", "bollard", "github.com/docker/docker"]),
    service("Podman", false, &["podman"]),
    service("Kubernetes", false, &["kubernetes", "@kubernetes/client-node", "k8s.io/client-go", "kube"]),
];

fn service_of(import: &str) -> Option<&'static Service> {
    let fits = |w: &str| import.strip_prefix(w).is_some_and(|r| r.is_empty() || r.starts_with(['.', '/', ':']));
    // The longest name wins, so @aws-sdk/client-s3 is S3 and the rest of @aws-sdk is AWS.
    let best = SERVICES.iter().filter_map(|s| Some((s.words.iter().filter(|w| fits(w)).map(|w| w.len()).max()?, s)));
    best.max_by_key(|b| b.0).map(|b| b.1)
}

#[derive(Default)]
pub struct Links {
    /// This file uses that file.
    pub uses: Vec<(usize, usize)>,
    /// This file calls a web address that file answers.
    pub calls: Vec<(usize, usize)>,
    pub outside: Vec<(usize, &'static Service)>,
}

pub fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |p| p.0)
}
pub fn last(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |p| p.1)
}
pub fn stem(path: &str) -> &str {
    let name = last(path);
    name.split_once('.').map_or(name, |p| p.0)
}
pub fn join(dir: &str, more: &str) -> String {
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    for p in more.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    parts.join("/")
}
pub fn within(path: &str, dir: &str) -> bool {
    dir.is_empty() || path == dir || path.strip_prefix(dir).is_some_and(|r| r.starts_with('/'))
}
/// How many folders two paths share from the top.
fn shared(a: &str, b: &str) -> usize {
    a.split('/').zip(b.split('/')).take_while(|(a, b)| a == b).count()
}

struct Index<'a> {
    files: &'a [File],
    by_path: HashMap<&'a str, usize>,
    /// All files with this name, whatever their folder.
    by_name: HashMap<&'a str, Vec<usize>>,
    /// One file of every folder that has some.
    folder: HashMap<&'a str, usize>,
    /// Python modules, Java classes and packages, PHP classes, Swift and Ruby types.
    known: HashMap<(Lang, String), usize>,
    crates: Vec<(String, String)>,
    manifests: &'a [Manifest],
    /// What a Python package hands on from its own modules.
    handed: HashMap<(usize, String), usize>,
}

pub fn links(files: &[File], manifests: &[Manifest]) -> Links {
    let mut x = Index {
        files,
        by_path: files.iter().enumerate().map(|(i, f)| (f.path.as_str(), i)).collect(),
        by_name: HashMap::new(),
        folder: HashMap::new(),
        known: HashMap::new(),
        crates: vec![],
        manifests,
        handed: HashMap::new(),
    };
    let mut doubles: HashSet<(Lang, String)> = HashSet::new();
    let packages: HashSet<&str> = files.iter().filter(|f| last(&f.path) == "__init__.py").map(|f| parent(&f.path)).collect();
    for (i, f) in files.iter().enumerate() {
        x.by_name.entry(last(&f.path)).or_default().push(i);
        x.folder.entry(parent(&f.path)).or_insert(i);
        match f.lang {
            Lang::Python => {
                let dir = parent(&f.path);
                let mut top = dir;
                while packages.contains(top) {
                    top = parent(top);
                }
                let module = |from: &str| {
                    let rest = f.path[from.len()..].trim_start_matches('/').trim_end_matches(".py").trim_end_matches("__init__");
                    rest.trim_end_matches('/').replace('/', ".")
                };
                for from in [top, ""] {
                    let m = module(from);
                    if !m.is_empty() {
                        x.known.entry((Lang::Python, m)).or_insert(i);
                    }
                }
            }
            Lang::Jvm => {
                x.known.entry((Lang::Jvm, format!("{}.{}", f.scan.home, stem(&f.path)))).or_insert(i);
                x.known.entry((Lang::Jvm, f.scan.home.clone())).or_insert(i);
            }
            Lang::Php => {
                x.known.entry((Lang::Php, format!("{}\\{}", f.scan.home, stem(&f.path)))).or_insert(i);
            }
            Lang::Swift | Lang::Ruby => {
                for t in &f.scan.types {
                    let key = (f.lang, t.clone());
                    if x.known.get(&key).is_some_and(|o| *o != i) {
                        // A name two files declare says nothing about which one is meant.
                        doubles.insert(key);
                    } else {
                        x.known.insert(key, i);
                    }
                }
            }
            _ => {}
        }
    }
    for d in doubles {
        x.known.remove(&d);
    }
    for m in manifests.iter().filter(|m| m.file == "Cargo.toml" && !m.name.is_empty()) {
        x.crates.push((m.name.replace('-', "_"), join(&m.dir, "src")));
    }
    for (i, f) in files.iter().enumerate().filter(|(_, f)| last(&f.path) == "__init__.py") {
        for import in &f.scan.imports {
            for name in &import.names {
                if let Some(to) = x.python_name(f, import, name).filter(|to| *to != i) {
                    x.handed.insert((i, name.clone()), to);
                }
            }
        }
    }

    let mut out = Links::default();
    let mut routes: HashMap<&str, usize> = HashMap::new();
    for (i, f) in files.iter().enumerate() {
        for r in &f.scan.routes {
            routes.entry(r).or_insert(i);
        }
    }
    let mut found: HashSet<usize> = HashSet::new();
    for (i, f) in files.iter().enumerate() {
        found.clear();
        for import in &f.scan.imports {
            let before = found.len();
            x.resolve(f, import, &mut found);
            if found.len() == before {
                if let Some(s) = service_of(&import.of) {
                    if !out.outside.iter().rev().take_while(|o| o.0 == i).any(|o| o.1.name == s.name) {
                        out.outside.push((i, s));
                    }
                }
            }
        }
        if matches!(f.lang, Lang::Swift | Lang::Ruby) {
            found.extend(f.scan.uses.iter().filter_map(|u| x.known.get(&(f.lang, u.clone()))));
        }
        found.remove(&i);
        let mut to: Vec<usize> = found.iter().copied().collect();
        to.sort_unstable();
        out.uses.extend(to.into_iter().map(|t| (i, t)));
        let mut called: Vec<usize> = f.scan.calls.iter().filter_map(|c| routes.get(c.as_str()).copied()).filter(|t| *t != i).collect();
        called.sort_unstable();
        called.dedup();
        out.calls.extend(called.into_iter().map(|t| (i, t)));
    }
    out
}

impl Index<'_> {
    fn at(&self, path: &str) -> Option<usize> {
        self.by_path.get(path).copied()
    }

    fn resolve(&self, f: &File, import: &Import, found: &mut HashSet<usize>) {
        let of = import.of.as_str();
        let one = match f.lang {
            Lang::Rust => self.rust(f, of),
            Lang::Script => self.script(f, of),
            Lang::Python => {
                if import.names.is_empty() {
                    found.extend(self.python(f, of));
                } else {
                    found.extend(import.names.iter().filter_map(|n| self.python_name(f, import, n)));
                }
                None
            }
            Lang::Go => self.manifests.iter().filter(|m| m.file == "go.mod").find_map(|m| {
                let rest = of.strip_prefix(m.name.as_str())?;
                self.folder.get(join(&m.dir, rest).as_str()).copied()
            }),
            Lang::Jvm => {
                let mut name = of;
                loop {
                    if let Some(i) = self.known.get(&(Lang::Jvm, name.into())) {
                        break Some(*i);
                    }
                    match name.rsplit_once('.') {
                        Some((up, _)) if up.contains('.') => name = up,
                        _ => break None,
                    }
                }
            }
            Lang::Swift => self.by_folder_name(of),
            Lang::C => self.c(f, of),
            Lang::Ruby => {
                let file = format!("{of}.rb");
                match of.strip_prefix("./") {
                    Some(_) => self.at(&join(parent(&f.path), &file)),
                    None => self.ending(&file, &f.path),
                }
            }
            Lang::Php => match of.strip_prefix("./") {
                Some(near) => self.at(&join(parent(&f.path), near)).or_else(|| self.at(near)),
                None => self.known.get(&(Lang::Php, of.into())).copied(),
            },
            Lang::Zig => self.zig(f, of),
        };
        found.extend(one);
    }

    /// The file whose path ends like this, closest to where it is asked for.
    fn ending(&self, tail: &str, near: &str) -> Option<usize> {
        let all = self.by_name.get(last(tail))?;
        let fits = |i: &&usize| {
            let p = &self.files[**i].path;
            p == tail || p.strip_suffix(tail).is_some_and(|r| r.ends_with('/'))
        };
        all.iter().filter(fits).max_by_key(|i| (shared(&self.files[**i].path, near), std::cmp::Reverse(self.files[**i].path.len()))).copied()
    }

    fn by_folder_name(&self, name: &str) -> Option<usize> {
        let at = self.folder.iter().filter(|(d, _)| last(d) == name).min_by_key(|(d, _)| (d.len(), **d))?;
        Some(*at.1)
    }

    /// Goes down folders and files as long as the names fit.
    fn rust_walk<'s>(&self, dir: &str, names: impl Iterator<Item = &'s str>) -> Option<usize> {
        let (mut dir, mut found) = (dir.to_string(), None);
        for n in names {
            let next = join(&dir, n);
            match self.at(&format!("{next}.rs")).or_else(|| self.at(&format!("{next}/mod.rs"))) {
                Some(i) => found = Some(i),
                None => break,
            }
            dir = next;
        }
        found
    }

    fn rust(&self, f: &File, of: &str) -> Option<usize> {
        let root = self.crates.iter().filter(|(_, src)| f.path.starts_with(&format!("{src}/"))).max_by_key(|(_, src)| src.len());
        let src = root.map_or_else(|| parent(&f.path).to_string(), |r| r.1.clone());
        let main = |src: &str| self.at(&format!("{src}/lib.rs")).or_else(|| self.at(&format!("{src}/main.rs")));
        let here = match last(&f.path) {
            "mod.rs" | "lib.rs" | "main.rs" => parent(&f.path).to_string(),
            _ => f.path.trim_end_matches(".rs").to_string(),
        };
        let mut names = of.split("::").peekable();
        match *names.peek()? {
            "crate" => {
                names.next();
                self.rust_walk(&src, names).or_else(|| main(&src))
            }
            "self" => {
                names.next();
                self.rust_walk(&here, names)
            }
            "super" => {
                let mut dir = here;
                while names.peek() == Some(&"super") {
                    names.next();
                    dir = parent(&dir).to_string();
                }
                let up = || self.at(&format!("{dir}/mod.rs")).or_else(|| self.at(&format!("{dir}.rs"))).or_else(|| main(&dir));
                self.rust_walk(&dir, names).or_else(up)
            }
            first => match self.crates.iter().find(|(name, _)| name == first) {
                Some((_, src)) => {
                    names.next();
                    self.rust_walk(src, names).or_else(|| main(src))
                }
                None => self.rust_walk(&here, names),
            },
        }
    }

    fn script_file(&self, path: &str) -> Option<usize> {
        const ENDS: &[&str] = &[".ts", ".tsx", ".js", ".jsx", ".vue", ".svelte", ".mjs", ".mts", ".cjs", ".astro"];
        let with = |p: &str| ENDS.iter().find_map(|e| self.at(&format!("{p}{e}")));
        self.at(path)
            .or_else(|| with(path))
            .or_else(|| with(path.strip_suffix(".js").or(path.strip_suffix(".mjs")).or(path.strip_suffix(".jsx"))?))
            .or_else(|| with(&join(path, "index")))
    }

    fn script(&self, f: &File, of: &str) -> Option<usize> {
        let of = of.split(['?', '#']).next().unwrap_or(of);
        let dir = parent(&f.path);
        if of.starts_with('.') {
            return self.script_file(&join(dir, of));
        }
        if let Some(rest) = of.strip_prefix('/') {
            return self.manifests.iter().filter(|m| m.file == "package.json").find_map(|m| self.script_file(&join(&m.dir, rest)));
        }
        for m in self.manifests.iter().filter(|m| !m.paths.is_empty() && within(dir, &m.dir)) {
            for (short, long) in &m.paths {
                let to = match short.strip_suffix('*') {
                    Some(s) => of.strip_prefix(s).map(|rest| long.replace('*', rest)),
                    None => (of == short).then(|| long.clone()),
                };
                if let Some(i) = to.and_then(|t| self.script_file(&join(&m.dir, &t))) {
                    return Some(i);
                }
            }
        }
        if let Some(rest) = of.strip_prefix("@/").or(of.strip_prefix("~/")) {
            let mut up = dir;
            loop {
                if let Some(i) = self.script_file(&join(up, rest)).or_else(|| self.script_file(&join(&join(up, "src"), rest))) {
                    return Some(i);
                }
                if up.is_empty() {
                    return None;
                }
                up = parent(up);
            }
        }
        // Another package of the same project.
        let own = |m: &&Manifest| m.file == "package.json" && !m.name.is_empty();
        let m = self.manifests.iter().filter(own).filter(|m| of == m.name || of.starts_with(&format!("{}/", m.name))).max_by_key(|m| m.name.len())?;
        let rest = of[m.name.len()..].trim_start_matches('/');
        let src = join(&m.dir, "src");
        let start = if rest.is_empty() { "index" } else { rest };
        self.script_file(&join(&src, start))
            .or_else(|| self.script_file(&join(&m.dir, start)))
            .or_else(|| self.folder.get(src.as_str()).or_else(|| self.folder.get(m.dir.as_str())).copied())
    }

    fn python(&self, f: &File, of: &str) -> Option<usize> {
        let dots = of.bytes().take_while(|b| *b == b'.').count();
        if dots > 0 {
            let mut dir = parent(&f.path);
            for _ in 1..dots {
                dir = parent(dir);
            }
            let path = join(dir, &of[dots..].replace('.', "/"));
            return self.at(&format!("{path}.py")).or_else(|| self.at(&join(&path, "__init__.py")));
        }
        let near = join(parent(&f.path), &of.replace('.', "/"));
        let mut name = of;
        loop {
            if let Some(i) = self.known.get(&(Lang::Python, name.into())) {
                return Some(*i);
            }
            match name.rsplit_once('.') {
                Some((up, _)) => name = up,
                // A script next to it, in a folder that is not a package.
                None => return self.at(&format!("{near}.py")),
            }
        }
    }

    /// The file behind one name in `from package import name`: a module, or where the package has it from.
    fn python_name(&self, f: &File, import: &Import, name: &str) -> Option<usize> {
        let end = if import.of.ends_with('.') { "" } else { "." };
        let whole = format!("{}{end}{name}", import.of);
        let package = self.python(f, &import.of);
        let module = self.python(f, &whole).filter(|m| Some(*m) != package);
        let mut at = module.or(package)?;
        for _ in 0..3 {
            match self.handed.get(&(at, name.to_string())) {
                Some(next) if *next != at => at = *next,
                _ => break,
            }
        }
        Some(at)
    }

    fn c(&self, f: &File, of: &str) -> Option<usize> {
        self.at(&join(parent(&f.path), of)).or_else(|| {
            const SYSTEM: &[&str] = &["string.h", "stdio.h", "stdlib.h", "math.h", "time.h", "errno.h", "assert.h", "signal.h", "types.h"];
            let found = if SYSTEM.contains(&of) || of.starts_with("sys/") { None } else { self.ending(of.trim_start_matches("../"), &f.path) };
            // A bare name far away is more likely the system's own header.
            found.filter(|i| of.contains('/') || shared(parent(&self.files[*i].path), parent(&f.path)) > 0 && !f.path.is_empty())
        })
    }

    fn zig(&self, f: &File, of: &str) -> Option<usize> {
        if of.ends_with(".zig") {
            return self.at(&join(parent(&f.path), of));
        }
        if matches!(of, "std" | "builtin" | "root") {
            return None;
        }
        // The build file gives modules their names. Nearly always it is the name of the file or of its folder, and the one
        // nearest to the top. A project inside the project has names of its own.
        let own = |p: &str| self.manifests.iter().filter(|m| m.file == "build.zig" && within(p, &m.dir)).map(|m| m.dir.len()).max();
        let here = own(&f.path);
        let fits = |i: &usize| own(&self.files[*i].path) == here;
        let high = |i: &usize| (self.files[*i].path.matches('/').count(), *i);
        let named: Vec<usize> = self.by_name.get(format!("{of}.zig").as_str()).into_iter().flatten().copied().filter(fits).collect();
        let homes = named.iter().copied().filter(|i| last(parent(&self.files[*i].path)) == of);
        homes.min_by_key(high).or_else(|| named.iter().copied().min_by_key(high)).or_else(|| self.by_folder_name(of).filter(fits))
    }
}
