---
title: Targets and credentials
description: Group a provider, region and per-harness model IDs under a named target. Bind credentials to helper commands and preview the resolved model before launch.
---

# Targets and credentials

A target groups a provider, region and per-harness model mappings. Two targets can use the same short model name and resolve to different native IDs. This lets you replace shell aliases with launch settings.

## Define a target

This example configures Codex for Amazon Bedrock runtime. Replace the region, model ID and helper path with values supported by your account. The helper must be executable and print the credential on standard output.

```jsonc "~/.config/kitrun/settings.jsonc"
{
  "skillsDir": "skills",
  "profilesDir": "profiles",
  "credentialHelpers": {
    "bedrock": { "command": "$DOTFILES/ai/scripts/get-bedrock-key.sh", "args": [] }
  },
  "targets": {
    "bedrock-us": {
      "provider": "amazon-bedrock-runtime",
      "region": "us-west-2",
      "harnesses": {
        "codex": {
          "models": { "daily": "YOUR_NATIVE_MODEL_ID" },
          "defaultModel": "daily",
          "env": { "AWS_BEARER_TOKEN_BEDROCK": { "helper": "bedrock" } }
        }
      }
    }
  },
  "harnesses": { "codex": { "defaultTarget": "bedrock-us" } }
}
```

Preview the mapping before you launch.

```sh
kitrun codex --target bedrock-us --model daily --dry-run
```

The preview shows the target, model ID and credential mapping. Credential commands run for the real launch and supply the child process's environment. Keep secrets in your credential provider. An unavailable target, missing model mapping or unsupported harness configuration stops the launch.

## Choose a base configuration

By default Kitrun reads the harness's native settings. Use `harnesses.<name>.baseConfig` to choose an alternative native configuration file. Relative paths in Kitrun settings resolve from `~/.config/kitrun/`. Paths can also use `~/`, `$NAME` and `${NAME}`.

Provider capabilities depend on the harness. Run a dry run separately for each harness in a target. A native argument passed after `--` can override the selection sent by Kitrun.
