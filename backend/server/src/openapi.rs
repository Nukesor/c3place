use std::{fs, path::PathBuf};

use api_types::{
    ChangePassword,
    CreateGroup,
    CreateGroupSession,
    Group,
    GroupSession,
    RegisterIdentity,
    UpdateGroupProfile,
};
use color_eyre::eyre::Context;
use utoipa::OpenApi;

use crate::{api::ErrorResponse, cli::OutputFormat, routes::*};

#[derive(OpenApi)]
#[openapi(
    paths(
        group_change_password,
        group_create,
        group_current,
        group_get,
        group_list,
        group_update_profile,
        health,
        login,
        register_identity,
        serve_floor,
    ),
    components(
        schemas(
            ChangePassword,
            CreateGroup,
            CreateGroupSession,
            ErrorResponse,
            Group,
            GroupSession,
            RegisterIdentity,
            UpdateGroupProfile,
        )
    ),
    tags(
        (name = "groups", description = "Group management endpoints"),
        (name = "identities", description = "Identity registration endpoints"),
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
