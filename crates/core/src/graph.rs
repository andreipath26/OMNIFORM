//! Conversion graph with explicit loss awareness.

use std::collections::{BTreeMap, VecDeque};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LossProfile {
    Lossless,
    Structural,
    Lossy,
}

impl fmt::Display for LossProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Lossless => "lossless",
            Self::Structural => "structural",
            Self::Lossy => "lossy",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionEdge {
    pub from: &'static str,
    pub to: &'static str,
    pub provider: &'static str,
    pub loss: LossProfile,
    pub notes: &'static str,
}

#[derive(Debug, Clone)]
pub struct ConversionGraph {
    edges: Vec<ConversionEdge>,
}

impl ConversionGraph {
    pub fn default_graph() -> Self {
        let edges = vec![
            // Built-in pure-Rust conversions (zero external dependencies)
            ConversionEdge {
                from: "json",
                to: "json",
                provider: "builtin-data",
                loss: LossProfile::Lossless,
                notes: "Validate and format JSON",
            },
            ConversionEdge {
                from: "yaml",
                to: "json",
                provider: "builtin-data",
                loss: LossProfile::Lossless,
                notes: "Convert YAML to formatted JSON",
            },
            ConversionEdge {
                from: "toml",
                to: "json",
                provider: "builtin-data",
                loss: LossProfile::Lossless,
                notes: "Convert TOML to formatted JSON",
            },
            ConversionEdge {
                from: "xml",
                to: "xml",
                provider: "builtin-data",
                loss: LossProfile::Lossless,
                notes: "Validate XML structure",
            },
            ConversionEdge {
                from: "csv",
                to: "tsv",
                provider: "builtin-data",
                loss: LossProfile::Lossless,
                notes: "Convert CSV to TSV",
            },
            ConversionEdge {
                from: "tsv",
                to: "csv",
                provider: "builtin-data",
                loss: LossProfile::Lossless,
                notes: "Convert TSV to CSV",
            },
            ConversionEdge {
                from: "csv",
                to: "jsonl",
                provider: "builtin-data",
                loss: LossProfile::Lossless,
                notes: "Convert CSV rows to JSON Lines",
            },
            ConversionEdge {
                from: "bmp",
                to: "ppm",
                provider: "builtin-image",
                loss: LossProfile::Lossless,
                notes: "24-bit BMP to binary PPM (P6)",
            },
            ConversionEdge {
                from: "ppm",
                to: "bmp",
                provider: "builtin-image",
                loss: LossProfile::Lossless,
                notes: "Binary PPM (P6) to 24-bit BMP",
            },
            ConversionEdge {
                from: "md",
                to: "html",
                provider: "builtin-data",
                loss: LossProfile::Structural,
                notes: "Markdown to standalone HTML5",
            },
            ConversionEdge {
                from: "html",
                to: "txt",
                provider: "builtin-data",
                loss: LossProfile::Lossy,
                notes: "Strip HTML tags to plain text",
            },
            ConversionEdge {
                from: "svg",
                to: "png",
                provider: "imagemagick",
                loss: LossProfile::Lossy,
                notes: "Rasterize SVG to PNG",
            },
            ConversionEdge {
                from: "ico",
                to: "png",
                provider: "imagemagick",
                loss: LossProfile::Lossless,
                notes: "Extract ICO icon to PNG",
            },
            ConversionEdge {
                from: "png",
                to: "ico",
                provider: "imagemagick",
                loss: LossProfile::Structural,
                notes: "Package PNG as ICO",
            },
            ConversionEdge {
                from: "md",
                to: "docx",
                provider: "pandoc",
                loss: LossProfile::Structural,
                notes: "Markdown to DOCX",
            },
            ConversionEdge {
                from: "md",
                to: "pdf",
                provider: "pandoc",
                loss: LossProfile::Structural,
                notes: "Markdown to PDF",
            },
            ConversionEdge {
                from: "epub",
                to: "pdf",
                provider: "pandoc",
                loss: LossProfile::Structural,
                notes: "EPUB to PDF",
            },
            // Image conversions via FFmpeg
            ConversionEdge {
                from: "png",
                to: "webp",
                provider: "ffmpeg",
                loss: LossProfile::Lossy,
                notes: "WebP encoding (lossy by default)",
            },
            ConversionEdge {
                from: "png",
                to: "jpg",
                provider: "ffmpeg",
                loss: LossProfile::Lossy,
                notes: "JPEG encoding drops alpha channel",
            },
            ConversionEdge {
                from: "jpg",
                to: "png",
                provider: "ffmpeg",
                loss: LossProfile::Lossless,
                notes: "Re-encode JPEG pixels into PNG",
            },
            ConversionEdge {
                from: "png",
                to: "bmp",
                provider: "ffmpeg",
                loss: LossProfile::Lossless,
                notes: "Uncompressed BMP export",
            },
            ConversionEdge {
                from: "bmp",
                to: "png",
                provider: "ffmpeg",
                loss: LossProfile::Lossless,
                notes: "Lossless PNG compression",
            },
            ConversionEdge {
                from: "webp",
                to: "png",
                provider: "ffmpeg",
                loss: LossProfile::Lossless,
                notes: "Decode WebP to PNG",
            },
            ConversionEdge {
                from: "tiff",
                to: "png",
                provider: "ffmpeg",
                loss: LossProfile::Lossless,
                notes: "TIFF to PNG",
            },
            // Audio conversions via FFmpeg
            ConversionEdge {
                from: "wav",
                to: "flac",
                provider: "ffmpeg",
                loss: LossProfile::Lossless,
                notes: "Lossless FLAC compression",
            },
            ConversionEdge {
                from: "flac",
                to: "wav",
                provider: "ffmpeg",
                loss: LossProfile::Lossless,
                notes: "Decode FLAC to PCM WAV",
            },
            ConversionEdge {
                from: "wav",
                to: "mp3",
                provider: "ffmpeg",
                loss: LossProfile::Lossy,
                notes: "Lossy MP3 encoding",
            },
            ConversionEdge {
                from: "wav",
                to: "ogg",
                provider: "ffmpeg",
                loss: LossProfile::Lossy,
                notes: "Lossy Vorbis/Opus encoding",
            },
            ConversionEdge {
                from: "mp3",
                to: "wav",
                provider: "ffmpeg",
                loss: LossProfile::Lossless,
                notes: "Decode MP3 to PCM WAV",
            },
            // Video conversions via FFmpeg
            ConversionEdge {
                from: "mp4",
                to: "mkv",
                provider: "ffmpeg",
                loss: LossProfile::Lossless,
                notes: "Container remux",
            },
            ConversionEdge {
                from: "mkv",
                to: "mp4",
                provider: "ffmpeg",
                loss: LossProfile::Structural,
                notes: "Container remux (stream compatibility checked)",
            },
            ConversionEdge {
                from: "mp4",
                to: "webm",
                provider: "ffmpeg",
                loss: LossProfile::Lossy,
                notes: "Transcode to VP9/Opus WebM",
            },
            ConversionEdge {
                from: "mov",
                to: "mp4",
                provider: "ffmpeg",
                loss: LossProfile::Structural,
                notes: "QuickTime to MP4",
            },
            ConversionEdge {
                from: "mp4",
                to: "mp3",
                provider: "ffmpeg",
                loss: LossProfile::Lossy,
                notes: "Extract audio track as MP3",
            },
            ConversionEdge {
                from: "mp4",
                to: "wav",
                provider: "ffmpeg",
                loss: LossProfile::Structural,
                notes: "Extract audio track as PCM WAV",
            },
            // Document conversions via LibreOffice
            ConversionEdge {
                from: "docx",
                to: "pdf",
                provider: "libreoffice",
                loss: LossProfile::Structural,
                notes: "Headless PDF export",
            },
            ConversionEdge {
                from: "odt",
                to: "pdf",
                provider: "libreoffice",
                loss: LossProfile::Structural,
                notes: "Headless PDF export",
            },
            ConversionEdge {
                from: "rtf",
                to: "pdf",
                provider: "libreoffice",
                loss: LossProfile::Structural,
                notes: "Headless PDF export",
            },
            ConversionEdge {
                from: "txt",
                to: "pdf",
                provider: "libreoffice",
                loss: LossProfile::Structural,
                notes: "Plain text to PDF",
            },
            ConversionEdge {
                from: "html",
                to: "pdf",
                provider: "libreoffice",
                loss: LossProfile::Structural,
                notes: "HTML to PDF",
            },
            // PDF structural operations via QPDF
            ConversionEdge {
                from: "pdf",
                to: "pdf",
                provider: "qpdf",
                loss: LossProfile::Lossless,
                notes: "Linearize, merge, or validate PDF",
            },
        ];
        Self { edges }
    }

    pub fn edges(&self) -> &[ConversionEdge] {
        &self.edges
    }

    pub fn targets_for(&self, from: &str) -> Vec<&ConversionEdge> {
        let from_lower = from.to_ascii_lowercase();
        self.edges.iter().filter(|e| e.from == from_lower).collect()
    }

    pub fn find_path(&self, from: &str, to: &str) -> Option<Vec<ConversionEdge>> {
        let start = from.to_ascii_lowercase();
        let goal = to.to_ascii_lowercase();

        if let Some(direct) = self
            .edges
            .iter()
            .filter(|e| e.from == start && e.to == goal)
            .min_by_key(|e| e.loss)
        {
            return Some(vec![direct.clone()]);
        }

        if start == goal {
            return None;
        }

        let mut queue = VecDeque::new();
        let mut parent: BTreeMap<String, ConversionEdge> = BTreeMap::new();
        queue.push_back(start.clone());

        while let Some(node) = queue.pop_front() {
            let mut candidates: Vec<&ConversionEdge> =
                self.edges.iter().filter(|e| e.from == node).collect();
            candidates.sort_by_key(|e| e.loss);
            for edge in candidates {
                if edge.to == start || parent.contains_key(edge.to) {
                    continue;
                }
                parent.insert(edge.to.to_owned(), edge.clone());
                if edge.to == goal {
                    let mut path = Vec::new();
                    let mut cur = goal;
                    while cur != start {
                        let e = parent.remove(&cur)?;
                        cur = e.from.to_owned();
                        path.push(e);
                    }
                    path.reverse();
                    return Some(path);
                }
                queue.push_back(edge.to.to_owned());
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_direct_and_multi_hop_paths_with_loss_info() {
        let graph = ConversionGraph::default_graph();
        let direct = graph.find_path("csv", "jsonl").unwrap();
        assert_eq!(direct.len(), 1);
        assert_eq!(direct[0].loss, LossProfile::Lossless);
        assert_eq!(direct[0].provider, "builtin-data");

        let multi = graph.find_path("mp3", "flac").unwrap();
        assert_eq!(multi.len(), 2);
        assert_eq!(multi[0].to, "wav");
        assert_eq!(multi[1].to, "flac");
    }
}
