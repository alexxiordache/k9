use poise::serenity_prelude as serenity;
use rand::seq::IndexedRandom;

type Error = Box<dyn std::error::Error + Send + Sync>;
type Context<'a> = poise::Context<'a, Data, Error>;

struct Data { quotes: Vec<String> }

fn load_quotes() -> Result<Vec<String>, Error> {
    let content = std::fs::read_to_string("data/quotes.txt")?;
    Ok(content.lines().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect())
}

/// Checks whether the bot is responding.
#[poise::command(slash_command)]
async fn ping(ctx: Context<'_>) -> Result<(), Error> {
    ctx.say("Pong!").await?;
    Ok(())
}

/// Sends a random Doctor Who quote.
#[poise::command(slash_command)]
async fn quote(ctx: Context<'_>) -> Result<(), Error> {
    match ctx.data().quotes.choose(&mut rand::rng()) {
        Some(q) => { ctx.say(q.as_str()).await?; }
        None => { ctx.say("No quotes available.").await?; }
    }
    Ok(())
}

#[tokio::main]
async fn main() {
    let token = std::env::var("DISCORD_TOKEN").expect("Missing Discord token");
    let intents = serenity::GatewayIntents::GUILDS;
    let framework = poise::Framework::builder()
        .options(poise::FrameworkOptions {
            commands: vec![ping(), quote()],
            ..Default::default()
        })
        .setup(|ctx, ready, _framework| {
            Box::pin(async move {
                poise::builtins::register_globally(ctx, &[ping(), quote()]).await?;
                println!("Logged in as {}", ready.user.name);
                Ok(Data { quotes: load_quotes()? })
            })
        })
        .build();
    let mut client = serenity::ClientBuilder::new(token, intents)
        .framework(framework)
        .await
        .expect("Error creating client");
    client.start().await.expect("Error starting client");
}
