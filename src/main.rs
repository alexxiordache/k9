use poise::serenity_prelude as serenity;
use rand::seq::IndexedRandom;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::time::{Duration, interval};

const QUIZ_CHANNEL_ID: u64 = 1580262219474673684;
const QUIZ_INTERVAL: u64 = 10;

async fn quiz_loop(
    http: Arc<serenity::Http>,
    quiz: Arc<Mutex<QuizState>>,
    questions: Vec<Question>,
) {
    let channel = serenity::ChannelId::new(QUIZ_CHANNEL_ID);
    let mut timer = interval(Duration::from_secs(QUIZ_INTERVAL));

    loop {
        timer.tick().await;
        let mut state = quiz.lock().await;

        if state.active_question.is_some() {
            continue;
        }

        let selected = questions.choose(&mut rand::rng()).cloned();

        if let Some(question) = selected {
            let message = format!("**Doctor Who Quiz**\n\n{}", question.text);
            match channel.say(&http, message).await {
                Ok(_) => {
                    state.active_question = Some(question);
                }
                Err(e) => {
                    eprintln!("Cannot post question: {}", e);
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct Episode {
    name: String,
    season: u32,
    number: Option<u32>,
    runtime: Option<u32>,

    #[serde(skip)]
    series: u32,
}

#[derive(Deserialize, Clone)]
struct Question {
    text: String,
    answers: Vec<String>,
}

struct QuizState {
    active_question: Option<Question>,
    points: HashMap<u64, u32>,
}

struct Data {
    quotes: Vec<String>,
    episodes: Vec<Episode>,
    quiz: Arc<Mutex<QuizState>>,
}

type Error = Box<dyn std::error::Error + Send + Sync>;
type Context<'a> = poise::Context<'a, Data, Error>;

fn load_quotes() -> Result<Vec<String>, Error> {
    let content = std::fs::read_to_string("data/quotes.txt")?;
    let mut quotes = Vec::new();
    for line in content.lines() {
        if !line.trim().is_empty() {
            quotes.push(line.trim().to_string());
        }
    }
    Ok(quotes)
}

fn load_episodes() -> Result<Vec<Episode>, Error> {
    let mut episodes: Vec<Episode> = Vec::new();
    for year in [1963, 2005, 2023] {
        let path = format!("data/episodes/{}.json", year);
        let content = std::fs::read_to_string(path)?;
        let mut current: Vec<Episode> = serde_json::from_str(&content)?;
        for episode in &mut current {
            episode.series = year;
        }
        episodes.append(&mut current);
    }
    Ok(episodes)
}

fn load_points() -> Result<HashMap<u64, u32>, Error> {
    let content = std::fs::read_to_string("data/points.json")?;
    let points: HashMap<u64, u32> = serde_json::from_str(&content)?;
    Ok(points)
}

fn load_questions() -> Result<Vec<Question>, Error> {
    let content = std::fs::read_to_string("data/questions.json")?;
    let questions: Vec<Question> = serde_json::from_str(&content)?;
    Ok(questions)
}

fn save_points(points: &HashMap<u64, u32>) -> Result<(), Error> {
    let content = serde_json::to_string_pretty(points)?;
    std::fs::write("data/points.json", content)?;
    Ok(())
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
    let quotes = &ctx.data().quotes;
    let selected = quotes.choose(&mut rand::rng());
    match selected {
        Some(q) => {
            ctx.say(q.as_str()).await?;
        }
        None => {
            ctx.say("No quotes available.").await?;
        }
    }
    Ok(())
}

/// Sends a picture of the specified Doctor.
#[poise::command(slash_command)]
async fn doctor(
    ctx: Context<'_>,
    #[description = "Doctor number (1-15)"] number: u32,
) -> Result<(), Error> {
    if !(1..=15).contains(&number) {
        ctx.say("Invalid Doctor number.").await?;
        return Ok(());
    }

    let path = format!("data/doctors/{}.jpg", number);
    let attachment = serenity::CreateAttachment::path(&path).await?;
    let reply = poise::CreateReply::default().attachment(attachment);
    ctx.send(reply).await?;

    Ok(())
}

/// Searches for Doctor Who episodes by title.
#[poise::command(slash_command)]
async fn episode(
    ctx: Context<'_>,
    #[description = "Episode title"] title: String,
) -> Result<(), Error> {
    let query = title.trim().to_lowercase();
    if query.is_empty() {
        ctx.say("Please enter an episode title.").await?;
        return Ok(());
    }

    let mut response = String::new();
    for ep in &ctx.data().episodes {
        if ep.name.to_lowercase().contains(&query) {
            let number = match ep.number {
                Some(n) => n.to_string(),
                None => String::from("Special"),
            };

            let runtime = match ep.runtime {
                Some(r) => format!("{} minutes", r),
                None => String::from("Unknown"),
            };

            let entry = format!(
                "**{}** (Doctor Who {})\n\
                 Season: {} | Episode: {}\n\
                 Runtime: {}\n\n",
                ep.name, ep.series, ep.season, number, runtime
            );

            if response.chars().count() + entry.chars().count() > 2000 {
                ctx.say(&response).await?;
                response.clear();
            }
            response.push_str(&entry);
        }
    }

    if response.is_empty() {
        ctx.say("No episodes found.").await?;
    } else {
        ctx.say(response).await?;
    }

    Ok(())
}

/// Displays the Doctor Who leaderboard.
#[poise::command(slash_command)]
async fn points(ctx: Context<'_>) -> Result<(), Error> {
    let mut leaderboard: Vec<(u64, u32)>;
    {
        let state = ctx.data().quiz.lock().await;
        leaderboard = state
            .points
            .iter()
            .map(|(&id, &score)| (id, score))
            .collect();
    }

    if leaderboard.is_empty() {
        ctx.say("No points yet.").await?;
        return Ok(());
    }
    leaderboard.sort_by_key(|a| std::cmp::Reverse(a.1));
    let mut response = String::from("**Doctor Who Leaderboard**\n\n");
    for (index, (id, score)) in leaderboard.iter().enumerate() {
        response.push_str(&format!("{}. <@{}> - {} points\n", index + 1, id, score));
    }
    ctx.say(response).await?;
    Ok(())
}

async fn event_handler(
    framework: poise::FrameworkContext<'_, Data, Error>,
    event: &serenity::FullEvent,
) -> Result<(), Error> {
    if let serenity::FullEvent::Message { new_message } = event {
        if new_message.author.bot || new_message.channel_id.get() != QUIZ_CHANNEL_ID{
            return Ok(());
        }
        let mut state = framework.user_data.quiz.lock().await;
        let answer = new_message.content.trim().to_lowercase();
        let correct = match &state.active_question {
            Some(question) => question
                .answers
                .iter()
                .any(|a| a.trim().to_lowercase() == answer),
            None => false,
        };

        if !correct {
            return Ok(());
        }
        let user_id = new_message.author.id.get();
        let score: &mut u32 = state.points.entry(user_id).or_insert(0);
        *score += 1;
        let total = *score;

        if let Err(e) = save_points(&state.points) {
            *state.points.get_mut(&user_id).unwrap() -= 1;
            return Err(e);
        }
        state.active_question = None;
        drop(state);
        new_message
            .reply(
                framework.serenity_context,
                format!(
                    "Correct! You earned 1 point. <@{}>'s total points: {}",
                    user_id, total
                ),
            )
            .await?;
    }
    Ok(())
}

#[tokio::main]
async fn main() {
    let token = std::env::var("DISCORD_TOKEN").expect("Missing Discord token");

    let intents = serenity::GatewayIntents::GUILDS
        | serenity::GatewayIntents::GUILD_MESSAGES
        | serenity::GatewayIntents::MESSAGE_CONTENT;

    let framework = poise::Framework::builder()
        .options(poise::FrameworkOptions {
            commands: vec![ping(), quote(), doctor(), episode(), points()],
            event_handler: |framework, event| Box::pin(event_handler(framework, event)),
            ..Default::default()
        })
        .setup(|ctx, ready, framework| {
            Box::pin(async move {
                poise::builtins::register_globally(ctx, &framework.options().commands).await?;

                println!("Logged in as {}", ready.user.name);

                let quotes = load_quotes()?;
                let episodes = load_episodes()?;
                let questions = load_questions()?;

                let quiz = Arc::new(Mutex::new(QuizState {
                    active_question: None,
                    points: load_points()?,
                }));

                tokio::spawn(quiz_loop(ctx.http.clone(), Arc::clone(&quiz), questions));

                Ok(Data {
                    quotes,
                    episodes,
                    quiz,
                })
            })
        })
        .build();

    let mut client = serenity::ClientBuilder::new(token, intents)
        .framework(framework)
        .await
        .expect("Error creating client");

    client.start().await.expect("Error starting client");
}
