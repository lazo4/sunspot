use std::{collections::HashMap, fs};

use anyhow::bail;
use ignore::Walk;
use rayon::prelude::*;
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use xxhash_rust::xxh3;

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

pub fn embed(client: &Client, text: Vec<String>) -> anyhow::Result<Vec<Vec<f32>>> {
    let resp = client
        .post("http://127.0.0.1:8081/v1/embeddings")
        .json(&EmbedRequest { input: text })
        .send()?;

    if !resp.status().is_success() {
        bail!("Error: {}", resp.status())
    };

    let embed = resp.json::<EmbedResponse>()?.data;

    Ok(embed.into_iter().map(|e| e.embedding).collect())
}

#[inline]
pub fn dot_product_f32(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
}

fn main() {
    let client = Client::new();

    let embeddings: HashMap<_, _> = Walk::new("/Users/Alessio/sacred_code/")
        .filter_map(|r| r.ok())
        .filter(|e| e.file_type().map_or(false, |ft| ft.is_file()))
        .par_bridge()
        .filter_map(|entry| {
            let p = entry.path();
            let metadata = entry.metadata().ok()?;

            if metadata.len() > 8_000 {
                return None;
            }

            let abs_path = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
            let hash = xxh3::xxh3_64(abs_path.as_os_str().as_encoded_bytes());

            let file_contents = fs::read_to_string(p).ok()?;

            let path_str = abs_path.to_string_lossy();

            // This can change in the future, if we index, say emails or text messages
            let file_title = abs_path.file_name().unwrap().to_string_lossy().to_string();

            println!("{}", path_str);

            let embedding = embed(
                &client,
                vec![format!("title: {} | text: {}", file_title, file_contents)],
            )
            .ok()?
            .into_iter()
            .next()?;

            Some((hash, embedding))
        })
        .collect();

    let query = format!("task: search result | query: {}", "embedding");

    let embed = embed(&client, vec![query]).unwrap();

    for (k, v) in embeddings {
        println!("{}: {}", k, dot_product_f32(&embed[0], &v));
    }
}
