// src/yt_info.rs
use anyhow::{Result, anyhow};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct VideoFormat {
    pub url: String,
    pub quality: String,
    pub mime_type: String,
    pub is_audio: bool,
    pub bitrate: Option<u32>,
}

#[derive(Debug)]
pub struct VideoInfo {
    pub title: String,
    pub duration: u32,
    pub formats: Vec<VideoFormat>,
}

pub async fn get_video_info(video_url: &str) -> Result<VideoInfo> {
    // For now, we'll use yt-dlp as a fallback to get video info
    // In a production version, you'd want to implement proper YouTube API parsing
    let output = Command::new("yt-dlp")
        .args(&["-j", "--no-warnings", video_url])
        .output()?;

    if !output.status.success() {
        return Err(anyhow!("Failed to get video info from yt-dlp"));
    }

    let yt_dlp_output: serde_json::Value = serde_json::from_slice(&output.stdout)?;

    let title = yt_dlp_output["title"]
        .as_str()
        .unwrap_or("unknown")
        .to_string();

    let duration = yt_dlp_output["duration"]
        .as_u64()
        .unwrap_or(0) as u32;

    let formats = parse_formats(&yt_dlp_output)?;

    Ok(VideoInfo {
        title,
        duration,
        formats,
    })
}

fn parse_formats(yt_dlp_output: &serde_json::Value) -> Result<Vec<VideoFormat>> {
    let mut formats = Vec::new();
    
    if let Some(formats_array) = yt_dlp_output["formats"].as_array() {
        for format in formats_array {
            if let Some(url) = format["url"].as_str() {
                let quality = format_quality_label(format);
                let mime_type = format["mime_type"]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
                
                let is_audio = mime_type.contains("audio");
                
                formats.push(VideoFormat {
                    url: url.to_string(),
                    quality,
                    mime_type,
                    is_audio,
                    bitrate: format["bitrate"].as_u64().map(|b| b as u32),
                });
            }
        }
    }

    Ok(formats)
}

fn format_quality_label(format: &serde_json::Value) -> String {
    if let Some(quality) = format["format_note"].as_str() {
        return quality.to_string();
    }
    
    if let Some(height) = format["height"].as_u64() {
        return format!("{}p", height);
    }
    
    if let Some(abr) = format["abr"].as_f64() {
        return format!("{}kbps audio", abr as u32);
    }
    
    "unknown".to_string()
}