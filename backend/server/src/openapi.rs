use std::{fs, path::PathBuf};

use api_types::{CreateUser, UpdateUserProfile, User};
use color_eyre::eyre::Context;
use utoipa::OpenApi;

use crate::{api::ErrorResponse, cli::OutputFormat, routes::*};

#[derive(OpenApi)]
#[openapi(
    paths(
        health,
        login,
        user_create,
        register_identity,
        serve_floor,
        user_current,
        user_get,
        user_list,
        user_update_profile,
    ),
    components(
        schemas(
            CreateUser,
            ErrorResponse,
            UpdateUserProfile,
            User,
        )
    ),
    tags(
        (name = "users", description = "User management endpoints"),
        (name = "logins", description = "Login management endpoints"),
        (name = "meta", description = "Meta endpoints"),
        (name = "media", description = "Rendered canvas images"),
    ),
    info(
        title = "c3place API",
        description = "A collaborative canvas for the Chaos Communication Congress",
        version = "1.0.0"
    )
)]
/// OpenAPI document definition for the HTTP API.
pub struct ApiDoc;

/// Generate the OpenAPI schema and write it to stdout or a file.
pub fn generate_openapi_schema(
    format: OutputFormat,
    output: Option<PathBuf>,
) -> color_eyre::Result<()> {
    let doc = ApiDoc::openapi();

    let schema_content = match format {
        OutputFormat::Json => doc
            .to_pretty_json()
            .wrap_err("Failed to serialize OpenAPI schema to JSON")?,
        OutputFormat::Yaml => {
            serde_yaml::to_string(&doc).wrap_err("Failed to serialize OpenAPI schema to YAML")?
        }
    };

    match output {
        Some(file_path) => {
            fs::write(&file_path, schema_content)
                .wrap_err("Failed to write OpenAPI schema to file")?;
            println!("OpenAPI schema written to: {}", file_path.display());
        }
        None => {
            println!("{schema_content}");
        }
    }

    Ok(())
}
