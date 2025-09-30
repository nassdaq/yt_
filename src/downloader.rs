// src/downloader.rs
use anyhow::Result;
use indicatif::{ProgressBar};
use reqwest::Client;
use tokio::fs::File;
use tokio::io::AsyncWriteExt;
use std::path::Path;


const CHUNK_SIZE: u64 = 1024 * 1024; // 1MB chunks

pub async fn download_file(
    url: &str,
    output_path: &Path,
    progress_bar: ProgressBar,
) -> Result<()> {
    let client = Client::new();
    
    // Get file size first
    let response = client.head(url).send().await?;
    let total_size = response
        .headers()
        .get("content-length")
        .and_then(|ct_len| ct_len.to_str().ok())
        .and_then(|ct_len| ct_len.parse().ok())
        .unwrap_or(0);

    progress_bar.set_length(total_size);
    
    if total_size == 0 {
        // Simple download for small files or unknown size
        download_simple(&client, url, output_path, progress_bar).await
    } else {
        // Multi-threaded download for larger files
        download_chunked(&client, url, output_path, total_size, progress_bar).await
    }
}

async fn download_simple(
    client: &Client,
    url: &str,
    output_path: &Path,
    progress_bar: ProgressBar,
) -> Result<()> {
    let mut response = client.get(url).send().await?;
    let mut file = File::create(output_path).await?;
    let mut downloaded: u64 = 0;

    while let Some(chunk) = response.chunk().await? {
        file.write_all(&chunk).await?;
        downloaded += chunk.len() as u64;
        progress_bar.set_position(downloaded);
    }

    progress_bar.finish_with_message("Download completed!");
    Ok(())
}

async fn download_chunked(
    client: &Client,
    url: &str,
    output_path: &Path,
    total_size: u64,
    progress_bar: ProgressBar,
) -> Result<()> {
    let num_chunks = (total_size + CHUNK_SIZE - 1) / CHUNK_SIZE;
    let mut handles = Vec::new();

    for chunk_index in 0..num_chunks {
        let start = chunk_index * CHUNK_SIZE;
        let end = if chunk_index == num_chunks - 1 {
            total_size - 1
        } else {
            (chunk_index + 1) * CHUNK_SIZE - 1
        };

        let chunk_url = url.to_string();
        let chunk_path = format!("{}.part{}", output_path.display(), chunk_index);
        let chunk_path_for_handle = chunk_path.clone();
        let chunk_pb = progress_bar.clone();

        let handle = tokio::spawn(async move {
            download_chunk(&chunk_url, &chunk_path_for_handle, start, end, chunk_pb).await
        });

        handles.push((chunk_index, handle, chunk_path));
    }

    // Wait for all chunks to complete and merge them
    let mut chunk_files = Vec::new();
    for (chunk_index, handle, chunk_path) in handles {
        match handle.await {
            Ok(Ok(())) => chunk_files.push((chunk_index, chunk_path)),
            Ok(Err(e)) => {
                eprintln!("Chunk {} failed to download: {}", chunk_index, e);
            }
            Err(e) => {
                eprintln!("Join error for chunk {}: {}", chunk_index, e);
            }
        }
    }

    // Sort chunks by index and merge
    chunk_files.sort_by_key(|(idx, _)| *idx);
    merge_chunks(&chunk_files, output_path).await?;

    // Cleanup chunk files
    for (_, chunk_path) in chunk_files {
        let _ = tokio::fs::remove_file(chunk_path).await;
    }

    progress_bar.finish_with_message("Download completed!");
    Ok(())
}

async fn download_chunk(
    url: &str,
    chunk_path: &str,
    start: u64,
    end: u64,
    progress_bar: ProgressBar,
) -> Result<()> {
    let client = Client::new();
    let response = client
        .get(url)
        .header("Range", format!("bytes={}-{}", start, end))
        .send()
        .await?;

    let mut file = File::create(chunk_path).await?;
    let mut downloaded: u64 = 0;

    // Use response.chunk() in a loop, similar to download_simple
    let mut response = response;
    while let Some(chunk) = response.chunk().await? {
        file.write_all(&chunk).await?;
        downloaded += chunk.len() as u64;
        progress_bar.set_position(downloaded);
    }

    Ok(())
}

async fn merge_chunks(chunk_files: &[(u64, String)], output_path: &Path) -> Result<()> {
    let mut output_file = File::create(output_path).await?;
    
    for (_, chunk_path) in chunk_files {
        let mut chunk_file = File::open(chunk_path).await?;
        tokio::io::copy(&mut chunk_file, &mut output_file).await?;
    }
    
    Ok(())
}