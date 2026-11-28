use astra_core::grading::{GradeResult, GradedItem};
use astra_db::{attempts, sessions, stats, users};

fn result(score: u32, total: u32) -> GradeResult {
    let items = (0..total)
        .map(|i| GradedItem {
            question_id: format!("vocab-q{i:03}"),
            part: "vocab".into(),
            choice: Some(1),
            key: if i < score { 1 } else { 2 },
            correct: i < score,
        })
        .collect();
    GradeResult { score, total, items }
}

#[tokio::test]
async fn first_finished_attempt_is_ranked_and_only_once() {
    let db = astra_db::connect_memory().await.unwrap();
    let alice = users::upsert(&db, "dev:alice", "alice", None).await.unwrap();
    let bob = users::upsert(&db, "dev:bob", "bob", None).await.unwrap();

    let a1 = attempts::start(&db, alice.id, "N4_x", "N4").await.unwrap();
    let f1 = attempts::finish(&db, &a1, &result(8, 10)).await.unwrap().unwrap();
    assert!(f1.ranked);
    assert!(attempts::finish(&db, &a1, &result(10, 10)).await.unwrap().is_none(), "cannot finish twice");

    let a2 = attempts::start(&db, alice.id, "N4_x", "N4").await.unwrap();
    let f2 = attempts::finish(&db, &a2, &result(10, 10)).await.unwrap().unwrap();
    assert!(!f2.ranked, "retries do not replace the first try");

    let b1 = attempts::start(&db, bob.id, "N4_x", "N4").await.unwrap();
    attempts::finish(&db, &b1, &result(9, 10)).await.unwrap().unwrap();

    let board = stats::unit_leaderboard(&db, "N4_x", 10).await.unwrap();
    let names: Vec<_> = board.iter().map(|r| (r.username.as_str(), r.score)).collect();
    assert_eq!(names, [("bob", 9), ("alice", 8)]);

    let global = stats::global_leaderboard(&db, Some("N4"), 10).await.unwrap();
    assert_eq!(global[0].username, "bob");

    let profile = stats::profile(&db, alice.id).await.unwrap();
    assert_eq!((profile.points, profile.units, profile.rank), (8, 1, Some(2)));
    assert_eq!(profile.parts[0].total, 20, "accuracy counts every finished attempt");

    assert_eq!(attempts::answer_choice(&db, a1.id, "vocab-q000").await.unwrap(), Some(Some(1)));
}

#[tokio::test]
async fn sessions_round_trip() {
    let db = astra_db::connect_memory().await.unwrap();
    let user = users::upsert(&db, "dev:carol", "carol", None).await.unwrap();
    let token = sessions::create(&db, user.id).await.unwrap();
    assert_eq!(sessions::user_for_token(&db, &token).await.unwrap().unwrap().id, user.id);
    sessions::delete(&db, &token).await.unwrap();
    assert!(sessions::user_for_token(&db, &token).await.unwrap().is_none());
}
