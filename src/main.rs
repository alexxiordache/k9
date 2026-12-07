use poise::serenity_prelude as serenity;
use rand::seq::IndexedRandom;
use serde::Deserialize;

type Error = Box<dyn std::error::Error + Send + Sync>;
type Context<'a> = poise::Context<'a, Data, Error>;

struct Data { quotes: Vec<String>, episodes: Vec<Episode> }

#[derive(Deserialize)]
struct Episode { name: String, season: u32, number: Option<u32>, runtime: Option<u32>, #[serde(skip)] series: u32 }

fn load_quotes() -> Result<Vec<String>, Error> {
    let content = std::fs::read_to_string("data/quotes.txt")?;
    Ok(content.lines().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect())
}
fn load_episodes() -> Result<Vec<Episode>, Error> {
    let mut episodes = Vec::new();
    for year in [1963, 2005, 2023] {
        let content = std::fs::read_to_string(format!("data/episodes/{}.json", year))?;
        let mut current: Vec<Episode> = serde_json::from_str(&content)?;
        for episode in &mut current { episode.series = year; }
        episodes.append(&mut current);
    }
    Ok(episodes)
}

/// Checks whether the bot is responding.
#[poise::command(slash_command)]
async fn ping(ctx: Context<'_>) -> Result<(), Error> { ctx.say("Pong!").await?; Ok(()) }

/// Sends a random Doctor Who quote.
#[poise::command(slash_command)]
async fn quote(ctx: Context<'_>) -> Result<(), Error> {
    match ctx.data().quotes.choose(&mut rand::rng()) { Some(q) => { ctx.say(q.as_str()).await?; }, None => { ctx.say("No quotes available.").await?; } }
    Ok(())
}

/// Sends a picture of the specified Doctor.
#[poise::command(slash_command)]
async fn doctor(ctx: Context<'_>, #[description = "Doctor number (1-15)"] number: u32) -> Result<(), Error> {
    if !(1..=15).contains(&number) { ctx.say("Invalid Doctor number.").await?; return Ok(()); }
    let path = format!("data/doctors/{}.jpg", number);
    let attachment = serenity::CreateAttachment::path(&path).await?;
    ctx.send(poise::CreateReply::default().attachment(attachment)).await?;
    Ok(())
}

/// Searches for Doctor Who episodes by title.
#[poise::command(slash_command)]
async fn episode(ctx: Context<'_>, #[description = "Episode title"] title: String) -> Result<(), Error> {
    let query = title.trim().to_lowercase();
    if query.is_empty() { ctx.say("Please enter an episode title.").await?; return Ok(()); }
    let mut response = String::new();
    for ep in &ctx.data().episodes {
        if ep.name.to_lowercase().contains(&query) {
            let number = ep.number.map_or_else(|| "Special".to_string(), |n| n.to_string());
            let runtime = ep.runtime.map_or_else(|| "Unknown".to_string(), |r| format!("{} minutes", r));
            let entry = format!("**{}** (Doctor Who {})\nSeason: {} | Episode: {}\nRuntime: {}\n\n", ep.name, ep.series, ep.season, number, runtime);
            if response.chars().count() + entry.chars().count() > 2000 { ctx.say(&response).await?; response.clear(); }
            response.push_str(&entry);
        }
    }
    if response.is_empty() { ctx.say("No episodes found.").await?; } else { ctx.say(response).await?; }
    Ok(())
}

#[tokio::main]
async fn main() {
    let token = std::env::var("DISCORD_TOKEN").expect("Missing Discord token");
    let intents = serenity::GatewayIntents::GUILDS;
    let framework = poise::Framework::builder()
        .options(poise::FrameworkOptions { commands: vec![ping(), quote(), doctor(), episode()], ..Default::default() })
        .setup(|ctx, ready, framework| {
            Box::pin(async move {
                poise::builtins::register_globally(ctx, &framework.options().commands).await?;
                println!("Logged in as {}", ready.user.name);
                Ok(Data { quotes: load_quotes()?, episodes: load_episodes()? })
            })
        }).build();
    let mut client = serenity::ClientBuilder::new(token, intents).framework(framework).await.expect("Error creating client");
    client.start().await.expect("Error starting client");
}
