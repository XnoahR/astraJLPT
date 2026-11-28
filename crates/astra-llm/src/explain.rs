//! Prompt for "explain this question". The answer key and the editorial
//! explanation are given to the model as ground truth, so it explains the
//! official answer instead of guessing its own.

use astra_core::content::{Question, Section, Unit};
use astra_core::text::html_to_text;
use astra_db::llm_log::Explanation;

use crate::provider::ChatMessage;

pub const MAX_FOLLOWUP_CHARS: usize = 1000;
/// Longest conversation sent back to the model (first explanation + follow-ups).
pub const MAX_THREAD: usize = 8;

pub fn system_prompt(language: &str) -> String {
    format!(
        "Kamu adalah tutor bahasa Jepang yang membantu pelajar berlatih soal JLPT.\n\
         \n\
         Setiap percakapan membahas satu soal. Kamu menerima teks soal, pilihan jawaban, \
         kunci jawaban resmi, jawaban pelajar, dan kadang pembahasan editorial.\n\
         \n\
         - Kunci jawaban adalah jawaban resmi. Jelaskan kenapa kunci itu benar. Kalau kamu \
           ragu dengan kuncinya, katakan bahwa kamu ragu, tapi jangan menggantinya.\n\
         - Kalau ada pembahasan editorial, jadikan itu rujukan utama.\n\
         - Kalau pelajar memilih jawaban lain, jelaskan kenapa pilihannya kurang tepat.\n\
         - Jelaskan arti kata atau pola tata bahasa yang diuji, beri furigana untuk kanji \
           yang sulit, dan beri satu atau dua contoh kalimat pendek beserta artinya.\n\
         - Teks bergaris bawah di soal ditandai dengan 【】. [gambar] berarti ada gambar \
           yang tidak bisa kamu lihat.\n\
         - Jawab dalam {language}. Pakai teks biasa; daftar dengan tanda '-' boleh, tapi \
           jangan pakai tabel atau heading markdown.\n\
         - Ringkas: biasanya 150–300 kata. Untuk pertanyaan lanjutan, jawab pertanyaannya \
           saja tanpa mengulang seluruh penjelasan."
    )
}

/// The first user message: everything the model needs to know about the question.
pub fn question_prompt(unit: &Unit, section: &Section, q: &Question, choice: Option<u8>) -> String {
    let mut out = format!("Paper: {} (level {}, {})\n", unit.id, unit.level, unit.title);
    let heading = section.heading_text();
    if !heading.is_empty() {
        out.push_str(&format!("Instruksi bagian:\n{heading}\n"));
    }

    let context = unit.context_for(&q.id);
    if !context.is_empty() {
        out.push_str("\nBahan bacaan untuk soal ini:\n");
        for block in context {
            out.push_str(&html_to_text(&block.content_html));
            out.push_str("\n\n");
        }
    }

    out.push_str(&format!("\nSoal ({}):\n{}\n\nPilihan:\n", q.id, html_to_text(&q.stem_html)));
    for (i, opt) in q.options_html.iter().enumerate() {
        out.push_str(&format!("{}. {}\n", i + 1, html_to_text(opt)));
    }

    let option_text = |n: u8| {
        q.options_html.get(n as usize - 1).map(|o| html_to_text(o)).unwrap_or_default()
    };
    if let Some(key) = q.key {
        out.push_str(&format!("\nKunci jawaban resmi: {key}. {}\n", option_text(key)));
    }
    match choice {
        Some(c) => out.push_str(&format!("Jawaban pelajar: {c}. {}\n", option_text(c))),
        None => out.push_str("Jawaban pelajar: tidak dijawab\n"),
    }
    if let Some(exp) = &q.explanation_html {
        out.push_str(&format!("\nPembahasan editorial:\n{}\n", html_to_text(exp)));
    }
    out.push_str("\nJelaskan soal ini.");
    out
}

/// Rebuild the conversation: the question prompt, then each stored answer and
/// follow-up in order, then the new follow-up (if any).
pub fn messages(question_prompt: String, thread: &[Explanation], new_followup: Option<&str>) -> Vec<ChatMessage> {
    let mut msgs = vec![ChatMessage::user(question_prompt)];
    for row in thread {
        if let Some(f) = &row.followup {
            msgs.push(ChatMessage::user(f.clone()));
        }
        msgs.push(ChatMessage::assistant(row.response.clone()));
    }
    if let Some(f) = new_followup {
        msgs.push(ChatMessage::user(f));
    }
    msgs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::Role;

    fn row(id: i64, parent: Option<i64>, followup: Option<&str>, response: &str) -> Explanation {
        Explanation {
            id,
            user_id: 1,
            parent_id: parent,
            unit: "u".into(),
            question_id: "q".into(),
            choice: Some(1),
            provider: "anthropic".into(),
            model: "m".into(),
            followup: followup.map(str::to_owned),
            response: response.into(),
            created_at: 0,
        }
    }

    #[test]
    fn thread_alternates_roles() {
        let thread = [row(1, None, None, "A1"), row(2, Some(1), Some("Q2"), "A2")];
        let msgs = messages("P".into(), &thread, Some("Q3"));
        let roles: Vec<_> = msgs.iter().map(|m| (m.role, m.content.as_str())).collect();
        assert_eq!(
            roles,
            [
                (Role::User, "P"),
                (Role::Assistant, "A1"),
                (Role::User, "Q2"),
                (Role::Assistant, "A2"),
                (Role::User, "Q3")
            ]
        );
    }
}
