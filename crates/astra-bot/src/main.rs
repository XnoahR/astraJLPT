//! Discord bot. It reads the same SQLite database as the web server, so run
//! both from the AstraRust folder with the same `.env`.
//!
//! Commands:
//! - `/leaderboard [level] [unit]`: global (optionally per level) or per-paper board
//! - `/profile [user]`: points, rank and accuracy of a Discord user

use anyhow::Context as _;
use astra_core::config::Config;
use astra_core::content::{part_label, LEVELS};
use astra_core::fmt_duration;
use astra_db::{stats, users, Db};
use poise::serenity_prelude as serenity;
use tracing_subscriber::EnvFilter;

struct Data {
    db: Db,
    public_url: String,
}

type Error = Box<dyn std::error::Error + Send + Sync>;
type Context<'a> = poise::Context<'a, Data, Error>;

const MEDALS: [&str; 3] = ["🥇", "🥈", "🥉"];

fn rank_label(i: usize) -> String {
    MEDALS.get(i).map(|m| (*m).to_owned()).unwrap_or_else(|| format!("`{:>2}.`", i + 1))
}

/// Discord markdown would mangle names like `__init__`.
fn escape(name: &str) -> String {
    name.chars()
        .flat_map(|c| match c {
            '*' | '_' | '~' | '|' | '`' | '>' => vec!['\\', c],
            c => vec![c],
        })
        .collect()
}

/// Leaderboard global, per level, atau per paper.
#[poise::command(slash_command)]
async fn leaderboard(
    ctx: Context<'_>,
    #[description = "Level: N1, N2, N3, N4 atau N5"] level: Option<String>,
    #[description = "ID paper, mis. N4_workbook_2018"] unit: Option<String>,
) -> Result<(), Error> {
    let data = ctx.data();

    if let Some(unit) = unit.map(|u| u.trim().to_owned()) {
        let rows = stats::unit_leaderboard(&data.db, &unit, 10).await?;
        let mut text = format!("**Leaderboard {unit}**\n");
        if rows.is_empty() {
            text.push_str("Belum ada skor (atau ID paper salah).");
        }
        for (i, r) in rows.iter().enumerate() {
            text.push_str(&format!(
                "{} **{}** {}/{} · {}\n",
                rank_label(i),
                escape(&r.username),
                r.score,
                r.total,
                fmt_duration(r.duration_s)
            ));
        }
        text.push_str(&format!("<{}/leaderboard/{unit}>", data.public_url));
        ctx.say(text).await?;
        return Ok(());
    }

    let level = level.map(|l| l.trim().to_uppercase());
    if let Some(l) = &level {
        if !LEVELS.contains(&l.as_str()) {
            ctx.say("Level harus salah satu dari N1, N2, N3, N4, N5.").await?;
            return Ok(());
        }
    }
    let rows = stats::global_leaderboard(&data.db, level.as_deref(), 10).await?;
    let mut text = match &level {
        Some(l) => format!("**Leaderboard {l}**\n"),
        None => "**Leaderboard global**\n".to_owned(),
    };
    if rows.is_empty() {
        text.push_str("Belum ada skor.");
    }
    for (i, r) in rows.iter().enumerate() {
        text.push_str(&format!(
            "{} **{}** {} poin · {} paper · {:.0}%\n",
            rank_label(i),
            escape(&r.username),
            r.points,
            r.units,
            r.accuracy_pct()
        ));
    }
    let query = level.map(|l| format!("?level={l}")).unwrap_or_default();
    text.push_str(&format!("<{}/leaderboard{query}>", data.public_url));
    ctx.say(text).await?;
    Ok(())
}

/// Statistik latihan seorang user.
#[poise::command(slash_command)]
async fn profile(
    ctx: Context<'_>,
    #[description = "User Discord (kosong = kamu sendiri)"] user: Option<serenity::User>,
) -> Result<(), Error> {
    let target = user.as_ref().unwrap_or_else(|| ctx.author());
    let data = ctx.data();
    let Some(account) = users::by_discord_id(&data.db, &target.id.to_string()).await? else {
        ctx.say(format!(
            "{} belum pernah login ke AstraRust. Login di <{}> dengan Discord dulu.",
            escape(&target.name),
            data.public_url
        ))
        .await?;
        return Ok(());
    };
    let p = stats::profile(&data.db, account.id).await?;
    let mut text = format!(
        "**{}** · peringkat {} · {} poin · {} paper\n",
        escape(&account.username),
        p.rank.map(|r| format!("#{r}")).unwrap_or_else(|| "–".into()),
        p.points,
        p.units
    );
    for part in &p.parts {
        let pct = if part.total == 0 { 0.0 } else { part.correct as f64 * 100.0 / part.total as f64 };
        text.push_str(&format!("- {}: {pct:.0}% ({}/{})\n", part_label(&part.part), part.correct, part.total));
    }
    text.push_str(&format!("<{}/u/{}>", data.public_url, account.id));
    ctx.say(text).await?;
    Ok(())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "astra_bot=info,poise=info".into()))
        .init();

    let config = Config::from_env()?;
    let token = config.discord_bot_token.clone().context("DISCORD_BOT_TOKEN is not set")?;
    let db = astra_db::connect(&config.database_url).await?;
    let guild = config.discord_guild_id;
    let public_url = config.public_url.clone();

    let framework = poise::Framework::builder()
        .options(poise::FrameworkOptions { commands: vec![leaderboard(), profile()], ..Default::default() })
        .setup(move |ctx, ready, framework| {
            Box::pin(async move {
                let commands = &framework.options().commands;
                match guild {
                    Some(id) => {
                        poise::builtins::register_in_guild(ctx, commands, serenity::GuildId::new(id)).await?;
                        tracing::info!("{} ready; commands registered in guild {id}", ready.user.name);
                    }
                    None => {
                        poise::builtins::register_globally(ctx, commands).await?;
                        tracing::info!("{} ready; global commands can take up to an hour to appear", ready.user.name);
                    }
                }
                Ok(Data { db, public_url })
            })
        })
        .build();

    let mut client = serenity::ClientBuilder::new(token, serenity::GatewayIntents::non_privileged())
        .framework(framework)
        .await?;
    client.start().await?;
    Ok(())
}
