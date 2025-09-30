mod yt_info;
mod downloader;

use anyhow::Result;
use clap::{Arg, Command};
use indicatif::{ProgressBar, ProgressStyle};
use std::path::Path;

#[tokio::main]
async fn main() -> Result<()> {
    let matches = Command::new("rust-yt-dl")
        .about("A fast YouTube downloader written in Rust")
        .arg(Arg::new("url")
            .help("YouTube URL to download")
            .required(true)
            .index(1))
        .arg(Arg::new("quality")
            .help("Video quality (1080p, 720p, 480p, audio)")
            .long("quality")
            .short('q')
            .default_value("best"))
        .arg(Arg::new("output")
            .help("Output filename")
            .long("output")
            .short('o'))
        .get_matches();

    let url = matches.get_one::<String>("url").unwrap();
    let quality = matches.get_one::<String>("quality").unwrap();
    let output = matches.get_one::<String>("output");

    download_video(url, quality, output).await?;
    Ok(())
}

async fn download_video(url: &str, quality: &str, output: Option<&String>) -> Result<()> {
    println!("🔍 Fetching video info...");
    let video_info = yt_info::get_video_info(url).await?;
    
    println!("📹 Title: {}", video_info.title);
    println!("⏱️ Duration: {} seconds", video_info.duration);
    
    // Select appropriate format based on quality
    let selected_format = select_format(&video_info.formats, quality);
    
    let default_filename = format!("{}.mp4", sanitize_filename(&video_info.title));
    let output_filename = output
        .map(|s| s.as_str())
        .unwrap_or(&default_filename);
    
    let pb = ProgressBar::new_spinner();
    pb.set_style(
        ProgressStyle::default_spinner()
            .template("{spinner} {msg} [{elapsed_precise}]")?
            .tick_strings(&["⡿", "⣟", "⣯", "⣷", "⣾", "⣽", "⣻", "⢿"]),
    );
    pb.set_message("Downloading...");
    
    downloader::download_file(&selected_format.url, Path::new(&output_filename), pb).await?;
    
    println!("✅ Download completed: {}", output_filename);
    Ok(())
}

fn select_format<'a>(formats: &'a [yt_info::VideoFormat], quality: &str) -> &'a yt_info::VideoFormat {
    if quality == "audio" {
        return formats.iter()
            .filter(|f| f.is_audio)
            .max_by_key(|f| f.bitrate.unwrap_or(0))
            .expect("No audio format found");
    }
    
    formats.iter()
        .filter(|f| !f.is_audio && f.quality.contains(quality))
        .max_by_key(|f| f.bitrate.unwrap_or(0))
        .or_else(|| formats.first())
        .expect("No suitable format found")
}

fn sanitize_filename(filename: &str) -> String {
    filename
        .chars()
        .map(|c| if c.is_alphanumeric() || c == ' ' { c } else { '_' })
        .collect()
}