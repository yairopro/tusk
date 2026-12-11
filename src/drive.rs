#[cfg(feature = "ssr")]
pub mod ssr {
    use crate::models::{Card, CardSummary, CardType, DriveFileListResponse};
    use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE, RANGE};
    use reqwest::Client;
    use serde_json::json;

    pub struct HeroUpload<'a> {
        pub original_filename: &'a str,
        pub mime_type: &'a str,
        pub data: &'a [u8],
    }

    /// List all card subfolders inside the user's selected deck folder
    pub async fn list_flashcard_folders(
        client: &Client,
        access_token: &str,
        deck_folder_id: &str,
    ) -> Result<Vec<CardSummary>, String> {
        // Step 1: List all subfolders in deck folder
        let folder_query = format!(
            "'{}' in parents and mimeType = 'application/vnd.google-apps.folder' and trashed = false",
            deck_folder_id.replace('\'', "\\'")
        );
        let folder_url = format!(
            "https://www.googleapis.com/drive/v3/files?q={}&fields=files(id,name)&pageSize=1000",
            urlencoding::encode(&folder_query)
        );

        let res = client
            .get(&folder_url)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| {
                tracing::error!("Drive API send error for deck folder {}: {}", deck_folder_id, e);
                e.to_string()
            })?;

        if !res.status().is_success() {
            let status = res.status();
            let err = res.text().await.unwrap_or_default();
            tracing::error!("Drive API error listing folders in {}: status={}, body={}", deck_folder_id, status, err);
            return Err(format!("Drive API list folders error (status {}): {}", status, err));
        }

        let folder_list: DriveFileListResponse = res.json().await.map_err(|e| e.to_string())?;
        if folder_list.files.is_empty() {
            return Ok(Vec::new());
        }

        let mut summaries = Vec::new();

        // Step 2: For each subfolder, query non-trashed files in that folder
        for folder in folder_list.files {
            let file_query = format!(
                "'{}' in parents and trashed = false",
                folder.id.replace('\'', "\\'")
            );
            let file_url = format!(
                "https://www.googleapis.com/drive/v3/files?q={}&fields=files(id,name,mimeType)",
                urlencoding::encode(&file_query)
            );

            let Ok(res) = client.get(&file_url).bearer_auth(access_token).send().await else {
                continue;
            };

            let Ok(file_list) = res.json::<DriveFileListResponse>().await else {
                continue;
            };

            // A folder is a valid card ONLY if it contains a file with f.name == "index.md"
            let has_index_md = file_list.files.iter().any(|f| f.name == "index.md");
            if !has_index_md {
                continue;
            }

            // Look for hero file: f.name.strip_prefix("hero.") whose extension matches CardType::media_from_extension
            let mut hero_type = None;
            for f in &file_list.files {
                if let Some(ext) = f.name.strip_prefix("hero.") {
                    if let Some(mtype) = CardType::media_from_extension(ext) {
                        hero_type = Some(mtype);
                        break;
                    }
                }
            }

            let card_type = hero_type.unwrap_or(CardType::Text);
            summaries.push(CardSummary {
                id: folder.id.clone(),
                name: folder.name.clone(),
                title: folder.name,
                card_type,
            });
        }

        summaries.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
        Ok(summaries)
    }

    /// Get details of a single flashcard from its folder
    pub async fn get_card(
        client: &Client,
        access_token: &str,
        folder_id: &str,
    ) -> Result<Card, String> {
        // Fetch folder metadata for title
        let folder_url = format!(
            "https://www.googleapis.com/drive/v3/files/{}?fields=id,name",
            folder_id
        );
        let folder_res = client
            .get(&folder_url)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !folder_res.status().is_success() {
            return Err("Card folder not found in Drive".to_string());
        }
        let folder_meta: serde_json::Value =
            folder_res.json().await.map_err(|e| e.to_string())?;
        let title = folder_meta["name"].as_str().unwrap_or("Untitled").to_string();

        // Query non-trashed files in folder_id
        let file_query = format!(
            "'{}' in parents and trashed = false",
            folder_id.replace('\'', "\\'")
        );
        let file_url = format!(
            "https://www.googleapis.com/drive/v3/files?q={}&fields=files(id,name,mimeType)",
            urlencoding::encode(&file_query)
        );

        let files_res = client
            .get(&file_url)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        let file_list: DriveFileListResponse = files_res.json().await.map_err(|e| e.to_string())?;

        // Find index_file where f.name == "index.md"
        let index_file = file_list
            .files
            .iter()
            .find(|f| f.name == "index.md")
            .ok_or_else(|| format!("Folder '{}' does not contain index.md", title))?;

        // Find optional hero_file
        let mut hero_file = None;
        for f in &file_list.files {
            if let Some(ext) = f.name.strip_prefix("hero.") {
                if CardType::media_from_extension(ext).is_some() {
                    hero_file = Some(f);
                    break;
                }
            }
        }

        // Fetch markdown content of index_file.id
        let media_url = format!(
            "https://www.googleapis.com/drive/v3/files/{}?alt=media",
            index_file.id
        );
        let content_res = client
            .get(&media_url)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !content_res.status().is_success() {
            let status = content_res.status();
            let err = content_res.text().await.unwrap_or_default();
            return Err(format!("Failed to download index.md (status {}): {}", status, err));
        }

        let content = content_res.text().await.unwrap_or_default();

        let hero = if let Some(hf) = hero_file {
            let ext = hf.name.rsplit('.').next().unwrap_or("bin");
            let media_type = CardType::media_from_extension(ext).unwrap_or(CardType::Audio);
            Some(crate::models::HeroMedia {
                file_id: hf.id.clone(),
                filename: hf.name.clone(),
                media_type,
                url: format!("/api/media/file/{}", hf.id),
            })
        } else {
            None
        };

        let card_type = hero.as_ref().map(|h| h.media_type).unwrap_or(CardType::Text);

        Ok(Card {
            id: folder_id.to_string(),
            name: title.clone(),
            title,
            card_type,
            content,
            hero,
        })
    }

    /// Unified save_card function
    pub async fn save_card(
        client: &Client,
        access_token: &str,
        deck_folder_id: &str,
        folder_id: Option<&str>,
        title: &str,
        content: &str,
        remove_hero: bool,
        hero_upload: Option<HeroUpload<'_>>,
    ) -> Result<String, String> {
        let card_folder_id = match folder_id {
            Some(id) if !id.is_empty() => {
                let rename_url = format!("https://www.googleapis.com/drive/v3/files/{}", id);
                let _ = client
                    .patch(&rename_url)
                    .bearer_auth(access_token)
                    .json(&json!({ "name": title }))
                    .send()
                    .await;
                id.to_string()
            }
            _ => {
                if content.trim().is_empty() && hero_upload.is_none() {
                    return Err("Card must have note text or hero media".to_string());
                }
                create_folder(client, access_token, deck_folder_id, title).await?
            }
        };

        // Query existing non-trashed files in card_folder_id
        let file_query = format!(
            "'{}' in parents and trashed = false",
            card_folder_id.replace('\'', "\\'")
        );
        let file_url = format!(
            "https://www.googleapis.com/drive/v3/files?q={}&fields=files(id,name)",
            urlencoding::encode(&file_query)
        );

        let res = client
            .get(&file_url)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        let list: DriveFileListResponse = res.json().await.map_err(|e| e.to_string())?;

        let mut existing_index_id = None;
        let mut existing_heroes = Vec::new();

        for f in list.files {
            if f.name == "index.md" {
                existing_index_id = Some(f.id);
            } else if f.name.starts_with("hero.") {
                existing_heroes.push(f);
            }
        }

        let will_have_hero = hero_upload.is_some() || (!remove_hero && !existing_heroes.is_empty());
        if content.trim().is_empty() && !will_have_hero {
            return Err("Card must have note text or hero media".to_string());
        }

        // Upsert index.md
        if let Some(idx_id) = existing_index_id {
            let update_url = format!(
                "https://www.googleapis.com/upload/drive/v3/files/{}?uploadType=media",
                idx_id
            );
            let res = client
                .patch(&update_url)
                .bearer_auth(access_token)
                .header(CONTENT_TYPE, "text/markdown; charset=UTF-8")
                .body(content.to_string())
                .send()
                .await
                .map_err(|e| e.to_string())?;
            if !res.status().is_success() {
                let err = res.text().await.unwrap_or_default();
                return Err(format!("Failed to update index.md: {}", err));
            }
        } else {
            upload_raw_file(
                client,
                access_token,
                &card_folder_id,
                "index.md",
                "text/markdown",
                content.as_bytes(),
            )
            .await?;
        }

        // Handle hero media
        if let Some(upload) = hero_upload {
            let ext = upload
                .original_filename
                .rsplit('.')
                .next()
                .unwrap_or("bin")
                .to_lowercase();
            if CardType::media_from_extension(&ext).is_none() {
                return Err(format!("Unsupported hero media format: .{}", ext));
            }
            let target_hero_name = format!("hero.{}", ext);

            let mut overwritten = false;
            for hf in existing_heroes {
                if hf.name == target_hero_name && !overwritten {
                    let update_url = format!(
                        "https://www.googleapis.com/upload/drive/v3/files/{}?uploadType=media",
                        hf.id
                    );
                    let res = client
                        .patch(&update_url)
                        .bearer_auth(access_token)
                        .header(CONTENT_TYPE, upload.mime_type)
                        .body(upload.data.to_vec())
                        .send()
                        .await
                        .map_err(|e| e.to_string())?;
                    if !res.status().is_success() {
                        let err = res.text().await.unwrap_or_default();
                        return Err(format!("Failed to update hero file: {}", err));
                    }
                    overwritten = true;
                } else {
                    let del_url = format!("https://www.googleapis.com/drive/v3/files/{}", hf.id);
                    let _ = client.delete(&del_url).bearer_auth(access_token).send().await;
                }
            }

            if !overwritten {
                upload_raw_file(
                    client,
                    access_token,
                    &card_folder_id,
                    &target_hero_name,
                    upload.mime_type,
                    upload.data,
                )
                .await?;
            }
        } else if remove_hero {
            for hf in existing_heroes {
                let del_url = format!("https://www.googleapis.com/drive/v3/files/{}", hf.id);
                let _ = client.delete(&del_url).bearer_auth(access_token).send().await;
            }
        }

        Ok(card_folder_id)
    }

    /// Trash a card folder
    pub async fn delete_card_folder(
        client: &Client,
        access_token: &str,
        folder_id: &str,
    ) -> Result<(), String> {
        let url = format!("https://www.googleapis.com/drive/v3/files/{}", folder_id);
        let res = client
            .patch(&url)
            .bearer_auth(access_token)
            .json(&json!({ "trashed": true }))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !res.status().is_success() {
            let err = res.text().await.unwrap_or_default();
            return Err(format!("Drive delete folder error: {}", err));
        }

        Ok(())
    }

    /// Stream media by file_id with Range support
    pub async fn fetch_media_by_id(
        client: &Client,
        access_token: &str,
        file_id: &str,
        range_header: Option<&str>,
    ) -> Result<(String, Option<String>, Option<String>, reqwest::Response), String> {
        let meta_url = format!(
            "https://www.googleapis.com/drive/v3/files/{}?fields=id,name,mimeType,size",
            file_id
        );
        let meta_res = client
            .get(&meta_url)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !meta_res.status().is_success() {
            return Err("File not found in Drive".to_string());
        }

        let meta: serde_json::Value = meta_res.json().await.map_err(|e| e.to_string())?;
        let mime_type = meta["mimeType"]
            .as_str()
            .unwrap_or("application/octet-stream")
            .to_string();

        let media_url = format!(
            "https://www.googleapis.com/drive/v3/files/{}?alt=media",
            file_id
        );
        let mut req = client.get(&media_url).bearer_auth(access_token);
        if let Some(range) = range_header {
            req = req.header(RANGE, range);
        }

        let media_res = req.send().await.map_err(|e| e.to_string())?;
        if !media_res.status().is_success() {
            return Err("Drive media download failed".to_string());
        }

        let content_range = media_res
            .headers()
            .get("Content-Range")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());

        let content_length = media_res
            .headers()
            .get("Content-Length")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());

        Ok((mime_type, content_range, content_length, media_res))
    }

    // --- Helpers ---

    async fn create_folder(
        client: &Client,
        access_token: &str,
        parent_id: &str,
        name: &str,
    ) -> Result<String, String> {
        let url = "https://www.googleapis.com/drive/v3/files";
        let body = json!({
            "name": name,
            "mimeType": "application/vnd.google-apps.folder",
            "parents": [parent_id]
        });

        let res = client
            .post(url)
            .bearer_auth(access_token)
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !res.status().is_success() {
            let err = res.text().await.unwrap_or_default();
            return Err(format!("Failed to create folder: {}", err));
        }

        let data: serde_json::Value = res.json().await.map_err(|e| e.to_string())?;
        let id = data["id"]
            .as_str()
            .ok_or_else(|| "Missing folder id in response".to_string())?;
        Ok(id.to_string())
    }

    /// List subfolders inside a specific parent folder ("root" or folder id)
    pub async fn list_folders(
        client: &Client,
        access_token: &str,
        parent_id: &str,
    ) -> Result<Vec<crate::models::FolderItem>, String> {
        let parent = if parent_id.trim().is_empty() {
            "root"
        } else {
            parent_id
        };
        let query = format!(
            "'{}' in parents and mimeType = 'application/vnd.google-apps.folder' and trashed = false",
            parent.replace('\'', "\\'")
        );
        let url = format!(
            "https://www.googleapis.com/drive/v3/files?q={}&fields=files(id,name)&orderBy=name&pageSize=1000",
            urlencoding::encode(&query)
        );

        let res = client
            .get(&url)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !res.status().is_success() {
            let err = res.text().await.unwrap_or_default();
            return Err(format!("Drive API list folders error: {}", err));
        }

        let folder_list: DriveFileListResponse = res.json().await.map_err(|e| e.to_string())?;
        Ok(folder_list
            .files
            .into_iter()
            .map(|f| crate::models::FolderItem {
                id: f.id,
                name: f.name,
            })
            .collect())
    }

    /// Create a new folder under a parent
    pub async fn create_subfolder(
        client: &Client,
        access_token: &str,
        parent_id: Option<&str>,
        name: &str,
    ) -> Result<crate::models::FolderItem, String> {
        let parent = parent_id.unwrap_or("root");
        let id = create_folder(client, access_token, parent, name).await?;
        Ok(crate::models::FolderItem {
            id,
            name: name.to_string(),
        })
    }

    async fn upload_raw_file(
        client: &Client,
        access_token: &str,
        parent_id: &str,
        name: &str,
        mime_type: &str,
        data: &[u8],
    ) -> Result<String, String> {
        let metadata = json!({
            "name": name,
            "parents": [parent_id],
            "mimeType": mime_type
        });

        let boundary = "-------314159265358979323846";
        let delimiter = format!("\r\n--{}\r\n", boundary);
        let close_delim = format!("\r\n--{}--", boundary);

        let mut body = Vec::new();
        body.extend_from_slice(delimiter.as_bytes());
        body.extend_from_slice(b"Content-Type: application/json; charset=UTF-8\r\n\r\n");
        body.extend_from_slice(metadata.to_string().as_bytes());
        body.extend_from_slice(delimiter.as_bytes());
        body.extend_from_slice(format!("Content-Type: {}\r\n\r\n", mime_type).as_bytes());
        body.extend_from_slice(data);
        body.extend_from_slice(close_delim.as_bytes());

        let url = "https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart";
        let mut headers = HeaderMap::new();
        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_str(&format!("Bearer {}", access_token)).unwrap(),
        );
        headers.insert(
            CONTENT_TYPE,
            HeaderValue::from_str(&format!("multipart/related; boundary={}", boundary)).unwrap(),
        );

        let res = client
            .post(url)
            .headers(headers)
            .body(body)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !res.status().is_success() {
            let err = res.text().await.unwrap_or_default();
            return Err(format!("Drive API upload error: {}", err));
        }

        let response_json: serde_json::Value = res.json().await.map_err(|e| e.to_string())?;
        let id = response_json["id"]
            .as_str()
            .ok_or_else(|| "Missing id in Drive response".to_string())?;
        Ok(id.to_string())
    }
}
