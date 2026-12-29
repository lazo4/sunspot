use std::fs;

use ignore::Walk;
use serde::{Deserialize, Serialize};

pub mod keyword_search;

#[derive(Debug, Deserialize, Serialize)]
struct EmbedRequest {
    input: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize)]
struct EmbedResponse {
    data: Vec<Embedding>,
}

#[derive(Debug, Deserialize, Serialize)]
struct Embedding {
    embedding: Vec<f32>,
}

fn main() {
    let mut embeddings: Vec<Vec<f32>> = vec![];

    let client = reqwest::blocking::Client::new();

    for result in Walk::new("/Users/Alessio/sacred_code/sunspot/") {
        let Ok(entry) = result else { continue };

        // No non-files allowed
        if !entry.file_type().map_or(false, |ft| ft.is_file()) {
            continue;
        }
        let p = entry.path();
        let Ok(metadata) = entry.metadata() else {
            continue;
        };

        let abs_path = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());

        let Ok(file_contents) = fs::read_to_string(p) else {
            continue;
        };

        let path_str = abs_path.to_string_lossy();

        // This can change in the future, if we index, say emails or text messages
        let file_title = abs_path.file_name().unwrap().to_string_lossy().to_string();

        println!("{}", path_str);

        let Ok(resp) = client
            .post("http://127.0.0.1:8081/v1/embeddings")
            .json(&EmbedRequest {
                input: vec![format!("title: {} | text: {}", file_title, file_contents)],
            })
            .send()
        else {
            continue;
        };

        if !resp.status().is_success() {
            continue;
        }

        let Ok(embed) = resp.json::<EmbedResponse>() else {
            continue;
        };

        embeddings.extend(embed.data.into_iter().map(|embed| embed.embedding));
    }
}
