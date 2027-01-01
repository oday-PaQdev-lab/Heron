use genai::chat::{ChatMessage, ChatRequest};
use genai::Client;
use serde_json::Value;
use std::fs;
use std::path::Path;
use tokio::sync::mpsc::Receiver;

pub async fn heron(
    mut rx: Receiver<Value>,
    target_language: String,
) -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new()?;

    let reports_dir = Path::new("reports");
    if !reports_dir.exists() {
        fs::create_dir_all(reports_dir)?;
    }

    while let Some(transaction) = rx.recv().await {
        let tx_id = &transaction["transaction_id"];
        let method = transaction["request"]["method"].as_str().unwrap_or("UNKNOWN");
        let url = transaction["request"]["url"].as_str().unwrap_or("N/A");
        let status = &transaction["response"]["status"];
        let tx_text = serde_json::to_string_pretty(&transaction)?;

        let system_prompt = format!(
            "You are an expert code and HTTP traffic analyzer. Write a well-structured, clean Markdown report in {}. Organize the report with clear headings (##), bullet points, tables if useful, and properly formatted code blocks.",
            target_language
        );

        let request = ChatRequest::new(vec![
            ChatMessage::system(system_prompt),
            ChatMessage::user(format!(
                "Analyze this transaction in detail:\n```json\n{}\n```",
                tx_text
            )),
        ]);

        match client
            .exec_chat("gemini-3-flash-preview", request, None)
            .await
        {
            Ok(response) => {
                let analysis = response.first_text().unwrap_or("No analysis available.");

               let full_markdown = format!(
                   "# Traffic Analysis Report #{tx_id}\n\n\
               | Property | Value |\n\
               | :--- | :--- |\n\
               | **Transaction ID** | `{tx_id}` |\n\
               | **Method** | `{method}` |\n\
               | **URL** | `{url}` |\n\
               | **Response Status** | `{status}` |\n\n\
               ---\n\n\
               {analysis}\n"
               );

                let file_path = reports_dir.join(format!("analysis_{}.md", tx_id));

                match fs::write(&file_path, full_markdown) {
                    Ok(_) => println!("[✅] Report saved successfully to: {}", file_path.display()),
                    Err(e) => eprintln!("[❌] Failed to save file {}: {}", file_path.display(), e),
                }
            }
            Err(e) => eprintln!("Gemini API Error: {}", e),
        }
    }

    Ok(())
}
