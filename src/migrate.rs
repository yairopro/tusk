use leptos::*;

#[component]
pub fn MigrateButton() -> impl IntoView {
    let (is_migrating, set_is_migrating) = create_signal(false);
    let (status_msg, set_status_msg) = create_signal(Option::<String>::None);

    let on_click = move |_| {
        if is_migrating.get() {
            return;
        }
        set_is_migrating.set(true);
        set_status_msg.set(Some("Migrating...".to_string()));

        spawn_local(async move {
            let res = gloo_net::http::Request::post("/api/cards/migrate")
                .send()
                .await;

            set_is_migrating.set(false);
            match res {
                Ok(resp) if resp.ok() => {
                    if let Ok(json) = resp.json::<serde_json::Value>().await {
                        let count = json["migrated"].as_u64().unwrap_or(0);
                        if count > 0 {
                            set_status_msg.set(Some(format!("✓ Migrated {} card(s)", count)));
                            if let Some(w) = web_sys::window() {
                                let _ = w.location().reload();
                            }
                        } else {
                            set_status_msg.set(Some("No legacy cards found".to_string()));
                        }
                    } else {
                        set_status_msg.set(Some("Migration complete".to_string()));
                    }
                }
                _ => {
                    set_status_msg.set(Some("Migration failed".to_string()));
                }
            }
        });
    };

    view! {
        <div>
            <button
                type="button"
                on:click=on_click
                disabled=move || is_migrating.get()
                class="w-full flex items-center gap-3 px-3 py-2.5 rounded-lg text-amber-300 hover:bg-slate-800 hover:text-amber-200 transition text-left text-sm font-medium disabled:opacity-50"
            >
                <span>"⚡"</span>
                <span>{move || if is_migrating.get() { "Migrating..." } else { "Migrate Legacy Media" }}</span>
            </button>
            {move || status_msg.get().map(|msg| view! {
                <div class="mt-1 px-3 text-[11px] text-amber-400 font-mono">{msg}</div>
            })}
        </div>
    }
}

#[cfg(feature = "ssr")]
pub mod ssr {
    use crate::auth::ssr::{ensure_valid_access_token, get_session_from_jar, save_session_to_jar};
    use crate::models::{CardType, DriveFileListResponse};
    use axum::http::StatusCode;
    use axum::response::Json;
    use axum_extra::extract::cookie::PrivateCookieJar;
    use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE};
    use reqwest::Client;
    use serde_json::json;

    pub async fn migrate_cards_handler(
        jar: PrivateCookieJar,
    ) -> Result<(PrivateCookieJar, Json<serde_json::Value>), (StatusCode, String)> {
        let mut session = get_session_from_jar(&jar)
            .ok_or_else(|| (StatusCode::UNAUTHORIZED, "Not authenticated".to_string()))?;

        let deck_folder_id = session
            .selected_folder_id
            .clone()
            .filter(|id| !id.is_empty())
            .ok_or_else(|| (StatusCode::BAD_REQUEST, "No deck folder selected".to_string()))?;

        let access_token = ensure_valid_access_token(&mut session)
            .await
            .map_err(|e| (StatusCode::UNAUTHORIZED, e))?;

        let jar = save_session_to_jar(jar, &session)
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

        let client = Client::new();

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
            .bearer_auth(&access_token)
            .send()
            .await
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

        if !res.status().is_success() {
            let err = res.text().await.unwrap_or_default();
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to list folders: {}", err),
            ));
        }

        let folder_list: DriveFileListResponse = res
            .json()
            .await
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

        let mut migrated_count: usize = 0;

        for folder in folder_list.files {
            let file_query = format!(
                "'{}' in parents and trashed = false",
                folder.id.replace('\'', "\\'")
            );
            let file_url = format!(
                "https://www.googleapis.com/drive/v3/files?q={}&fields=files(id,name)",
                urlencoding::encode(&file_query)
            );

            let Ok(files_res) = client.get(&file_url).bearer_auth(&access_token).send().await else {
                continue;
            };
            let Ok(file_list) = files_res.json::<DriveFileListResponse>().await else {
                continue;
            };

            let has_index_md = file_list.files.iter().any(|f| f.name == "index.md");
            let has_hero = file_list.files.iter().any(|f| {
                f.name
                    .strip_prefix("hero.")
                    .and_then(CardType::media_from_extension)
                    .is_some()
            });

            let legacy_file = file_list.files.iter().find(|f| {
                f.name
                    .strip_prefix("index.")
                    .and_then(CardType::media_from_extension)
                    .is_some()
            });

            if let Some(legacy) = legacy_file {
                let ext = legacy
                    .name
                    .strip_prefix("index.")
                    .unwrap_or("bin")
                    .to_lowercase();

                if !has_hero {
                    let rename_url =
                        format!("https://www.googleapis.com/drive/v3/files/{}", legacy.id);
                    let rename_res = client
                        .patch(&rename_url)
                        .bearer_auth(&access_token)
                        .json(&json!({ "name": format!("hero.{}", ext) }))
                        .send()
                        .await
                        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

                    if !rename_res.status().is_success() {
                        continue;
                    }
                }

                if !has_index_md {
                    if create_empty_index_md(&client, &access_token, &folder.id)
                        .await
                        .is_err()
                    {
                        continue;
                    }
                }

                migrated_count += 1;
            }
        }

        Ok((jar, Json(json!({ "migrated": migrated_count }))))
    }

    async fn create_empty_index_md(
        client: &Client,
        access_token: &str,
        parent_id: &str,
    ) -> Result<(), String> {
        let metadata = json!({
            "name": "index.md",
            "parents": [parent_id],
            "mimeType": "text/markdown"
        });

        let boundary = "-------314159265358979323846";
        let delimiter = format!("\r\n--{}\r\n", boundary);
        let close_delim = format!("\r\n--{}--", boundary);

        let mut body = Vec::new();
        body.extend_from_slice(delimiter.as_bytes());
        body.extend_from_slice(b"Content-Type: application/json; charset=UTF-8\r\n\r\n");
        body.extend_from_slice(metadata.to_string().as_bytes());
        body.extend_from_slice(delimiter.as_bytes());
        body.extend_from_slice(b"Content-Type: text/markdown\r\n\r\n");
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
            return Err(format!("Drive upload error: {}", err));
        }
        Ok(())
    }
}
