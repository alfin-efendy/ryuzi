# Surface: F04 Provider access and models

Every item that the extraction method of the root spec ([product-parity](../../2026-12-17-product-parity/spec.md), "The reference extraction method") returns for F04, with its owning requirement of [spec.md](../spec.md). The ownership rules of this family are in spec.md, "Ownership in this family". The rows R46 to R53 are Ryuzi's own and have no reference item.

| Item | Kind | Reference evidence | Requirement |
|---|---|---|---|
| `--advisor` | option | chunk-ht86dyvc.js: "new wi("--advisor <model>","Turn on the advisor tool with this model" | R44 |
| `--allow-account-switch` | option | strings 2.1.358: "To continue on the current sign-in, add --allow-account-switch (same session)" | R70 |
| `--allow-other-models` | option | chunk-ht86dyvc.js: "new wi("--allow-other-models","With --client-data-url: start on a model" | R31 |
| `--betas` | option | chunk-ht86dyvc.js: ".option("--betas <betas...>","Beta headers to include in API requests" | R40 |
| `--client-data-url` | option | chunk-ht86dyvc.js: "new wi("--client-data-url <url>","URL for a signed configuration document" | R31 |
| `--effort` | option | chunk-ht86dyvc.js: "new wi("--effort <level>"" | R35 |
| `--enable-auth-status` | option | chunk-ht86dyvc.js: "new wi("--enable-auth-status","Enable auth status messages in SDK mode"" | R20 |
| `--fast-mode` | option | chunk-ht86dyvc.js: "new wi("--fast-mode <on" | R39 |
| `--host-auth-is-org-sign-in` | option | chunk-ht86dyvc.js: "new wi("--host-auth-is-org-sign-in","The ANTHROPIC_AUTH_TOKEN this host manages" | R19 |
| `--include-unsupported-models` | option | chunk-ht86dyvc.js: "new wi("--include-unsupported-models","Offer models your account can use" | R31 |
| `--launch-model-request` | option | chunk-ht86dyvc.js: "new wi("--launch-model-request <request>")" | R31 |
| `--max-thinking-tokens` | option | chunk-ht86dyvc.js: "new wi("--max-thinking-tokens <tokens>","[DEPRECATED" | R38 |
| `--model` | option | chunk-ht86dyvc.js: ".option("--model <model>","Model for the current session" | R22 |
| `--thinking` | option | chunk-ht86dyvc.js: "new wi("--thinking <mode>","Thinking mode: enabled (equivalent to adaptive)" | R38 |
| `auth login --claudeai` | option | chunk-sk23fbq3.js: ".option("--claudeai","Use Claude subscription (default)")" | R3 |
| `auth login --console` | option | chunk-sk23fbq3.js: ".option("--console","Use Anthropic Console (API usage billing)" | R3 |
| `auth login --email` | option | chunk-sk23fbq3.js: ".option("--email <email>","Fill in the email address on the login page")" | R3 |
| `auth login --gateway-json` | option | chunk-sk23fbq3.js: "new wi("--gateway-json","For a program that shows the Cloud gateway sign-in" | R21 |
| `auth login --organization-gateway` | option | chunk-sk23fbq3.js: "new wi("--organization-gateway","Sign in to your organization's gateway" | R21 |
| `auth login --sso` | option | chunk-sk23fbq3.js: ".option("--sso","Log in with SSO")" | R3 |
| `auth logout --json` | option | chunk-sk23fbq3.js: "lo.command("logout").description("Log out from your Anthropic account").addOption(new wi("--json"" | R4 |
| `auth status --json` | option | chunk-sk23fbq3.js: ".option("--json","Output as JSON (default)")" | R1 |
| `auth status --text` | option | chunk-sk23fbq3.js: ".option("--text","Output as plain text")" | R2 |
| `auth` | subcommand | chunk-sk23fbq3.js: "s.command("auth").description("Manage authentication")" | R1 |
| `auth login` | subcommand | chunk-sk23fbq3.js: "lo.command("login").description("Sign in to your Anthropic account")" | R3 |
| `auth logout` | subcommand | chunk-sk23fbq3.js: "lo.command("logout").description("Log out from your Anthropic account")" | R4 |
| `auth status` | subcommand | chunk-sk23fbq3.js: "lo.command("status").description("Show authentication status")" | R1 |
| `setup-token` | subcommand | chunk-sk23fbq3.js: "s.command("setup-token").description("Set up a long-lived authentication token" | R5 |
| `/advisor` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"advisor",description:"Let Claude consult a stronger model at key moments"" | R44 |
| `/effort` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"effort",description:"Set the model's effort level"" | R34 |
| `/extra-usage` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"extra-usage",description:"Renamed to /usage-credits"" | R43 |
| `/fast` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"fast",get description(){return" | R39 |
| `/limit-reset` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:gte,get description(){return C1e()?"Use an available limit reset" | R43 |
| `/login` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"login",get description(){return x5t()?"Switch Anthropic accounts"" | R6 |
| `/logout` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"logout",description:"Sign out from your Anthropic account"" | R7 |
| `/low-priority` | slash-command | chunk-apeq4vjx.js: "type:"local",name:xht,description:"Continue now at lower priority after reaching your 5-hour limit" | R43 |
| `/model` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"model",get description(){return" | R24 |
| `/pro-trial-expired` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"pro-trial-expired",description:"Options shown when the Pro plan" | R43 |
| `/rate-limit-options` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"rate-limit-options",description:"Manage usage limits and upgrade options"" | R43 |
| `/setup-bedrock` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"setup-bedrock",description:"Change Amazon Bedrock authentication" | R18 |
| `/setup-vertex` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"setup-vertex",description:"Change Google Vertex AI authentication" | R18 |
| `/status` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"status",description:"Show version, account, model, MCP servers" | R8 |
| `/upgrade` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"upgrade",description:"Upgrade your plan for higher rate limits" | R43 |
| `/usage` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"usage",aliases:["cost","stats"]" | R41 |
| `/usage-credits` | slash-command | chunk-apeq4vjx.js: "type:"local-jsx",name:"usage-credits",description:"Configure usage credits" | R43 |
| `advisorModel` | setting-key | chunk-w5hzhzjk.js: "advisorModel:()=>n().optional().describe("Advisor model for the server-side advisor tool." | R44 |
| `allowedProviders` | setting-key | chunk-w5hzhzjk.js: "allowedProviders:()=>iu((l)=>Array.isArray(l)?l.filter(cxs):l,P(B(_wn))).optional().catch(void 0).describe(" | R16 |
| `alwaysThinkingEnabled` | setting-key | chunk-w5hzhzjk.js: "alwaysThinkingEnabled:()=>M().optional().describe("When false, thinking is disabled. When absent or true, thinking is ena" | R38 |
| `apiKeyHelper` | setting-key | chunk-w5hzhzjk.js: "apiKeyHelper:()=>n().optional().describe("Path to a script that outputs authentication values" | R10 |
| `autoContinueAtUsageLimit` | setting-key | chunk-w5hzhzjk.js: "autoContinueAtUsageLimit:()=>M().optional().describe("When a claude.ai usage limit stops your session, wait for the limit to" | R54 |
| `availableModels` | setting-key | chunk-w5hzhzjk.js: "availableModels:()=>P(n()).optional().describe('Allowlist of models that users can select. Accepts family aliases ("opus" | R28 |
| `availableModelsMatch` | setting-key | chunk-w5hzhzjk.js: "availableModelsMatch:()=>B(["prefix" | R28 |
| `awsAuthRefresh` | setting-key | chunk-w5hzhzjk.js: "awsAuthRefresh:()=>n().optional().describe("Path to a script that refreshes AWS authentication" | R17 |
| `awsCredentialExport` | setting-key | chunk-w5hzhzjk.js: "awsCredentialExport:()=>n().optional().describe("Path to a script that exports AWS credentials" | R17 |
| `customHeadersHelper` | setting-key | changelog 2.1.341: "Added `customHeadersHelper`, a setting for a command that adds HTTP headers to model requests" | R69 |
| `deniedModels` | setting-key | chunk-w5hzhzjk.js: "deniedModels:()=>P(n()).optional().describe('Models users cannot select, even when availableModels allows them. A family alias ("opus" | R28 |
| `effortLevel` | setting-key | chunk-w5hzhzjk.js: "effortLevel:()=>B(["low" | R36 |
| `enforceAvailableModels` | setting-key | chunk-w5hzhzjk.js: "enforceAvailableModels:()=>M().optional().describe("When true and availableModels is a non-empty array, the Default model " | R28 |
| `fastMode` | setting-key | chunk-w5hzhzjk.js: "fastMode:()=>M().optional().describe("When true, fast mode is enabled. When absent or false, fast mode is of" | R39 |
| `fastModePerSessionOptIn` | setting-key | chunk-w5hzhzjk.js: "fastModePerSessionOptIn:()=>M().optional().describe("When true, fast mode does not persist across sessions. Each session st" | R39 |
| `forceLoginGatewayUrl` | setting-key | chunk-w5hzhzjk.js: "forceLoginGatewayUrl:()=>n().min(1).optional().catch(void 0).describe('Cloud gateway URL to pre-fill during login, alongside forceLoginMethod: "gateway" | R21 |
| `forceLoginMethod` | setting-key | chunk-w5hzhzjk.js: "forceLoginMethod:()=>B(["claudeai" | R16 |
| `forceLoginOrgUUID` | setting-key | chunk-w5hzhzjk.js: "forceLoginOrgUUID:()=>ct([Oi(),P(Oi())]).optional().describe("Organization UUID to require for OAuth login. Accepts a single UUID st" | R16 |
| `gcpAuthRefresh` | setting-key | chunk-w5hzhzjk.js: "gcpAuthRefresh:()=>n().optional().describe("Command to refresh GCP authentication (e.g., gcloud auth application-d" | R17 |
| `inferenceIdpOidc` | setting-key | changelog 2.1.347: "set `inferenceIdpOidc` and `ANTHROPIC_BASE_URL` in managed settings" | R21 |
| `lockedEffortLevel` | setting-key | changelog 2.1.340: "Added `lockedEffortLevel` to managed settings, so admins can lock the effort level" | R71 |
| `maxEffortLevel` | setting-key | chunk-w5hzhzjk.js: "maxEffortLevel:()=>B(tl).optional().catch(void 0).describe("Maximum effort level. Anything above it (an /effort or /model pick, --" | R37 |
| `model` | setting-key | chunk-w5hzhzjk.js: "model:()=>n().optional().describe("Override the default model used by Claude Code" | R23 |
| `modelCatalogPublicKey` | setting-key | chunk-w5hzhzjk.js: "modelCatalogPublicKey:()=>n().optional().describe('@internal PEM-encoded RSA public key (SubjectPublicKeyInfo, "-----BEGIN PUBLIC KEY-----" | R31 |
| `modelCatalogUrl` | setting-key | chunk-w5hzhzjk.js: "modelCatalogUrl:()=>n().optional().describe("@internal URL of the published model-catalog document Claude Code read" | R31 |
| `modelOverrides` | setting-key | chunk-w5hzhzjk.js: "modelOverrides:()=>Te(n(),n()).optional().describe('Override mapping from Anthropic model ID (e.g. "claude-opus-4-6" | R17 |
| `modelPicker` | setting-key | chunk-w5hzhzjk.js: "modelPicker:()=>u({options:P(dwr()).describe("Rows to show in the /model picker, in order." | R28 |
| `modelPricing` | setting-key | chunk-w5hzhzjk.js: "modelPricing:()=>u({multiplier:Tyl(),overrides:Te(n(),Eyl()).optional()}).optional().describe("Price usage at your organization's contracted rates instead of list pr" | R42 |
| `modelSettings` | setting-key | chunk-w5hzhzjk.js: "modelSettings:()=>iu((l)=>typeof l==="object" | R36 |
| `proxyAuthHelper` | setting-key | chunk-w5hzhzjk.js: ",proxyAuthHelper:()=>n().optional().describe("Shell command that outputs a Proxy-Authorization header value (E" | R57 |
| `switchModelsOnFlag` | setting-key | chunk-w5hzhzjk.js: "switchModelsOnFlag:()=>M().optional().describe("When safeguards flag a message, automatically switch to a different mo" | R55 |
| `_CLAUDE_CODE_ASSUME_FIRST_PARTY_BASE_URL` | env-var | chunk-gw03y702.js: "_CLAUDE_CODE_ASSUME_FIRST_PARTY_BASE_URL:()=>" | R56 |
| `AGENT_PROXY_AUTH_TOKEN` | env-var | chunk-gw03y702.js: "AGENT_PROXY_AUTH_TOKEN:()=>po" | R57 |
| `AGENT_PROXY_URL` | env-var | chunk-gw03y702.js: "AGENT_PROXY_URL:()=>WB" | R57 |
| `ALL_PROXY` | env-var | chunk-gw03y702.js: "ALL_PROXY:()=>_M" | R57 |
| `ANTHROPIC_API_KEY` | env-var | chunk-gw03y702.js: "ANTHROPIC_API_KEY:()=>ro" | R9 |
| `ANTHROPIC_AUTH_TOKEN` | env-var | chunk-gw03y702.js: "ANTHROPIC_AUTH_TOKEN:()=>eo" | R10 |
| `ANTHROPIC_AWS_API_KEY` | env-var | chunk-gw03y702.js: "ANTHROPIC_AWS_API_KEY:()=>Co" | R17 |
| `ANTHROPIC_AWS_BASE_URL` | env-var | chunk-gw03y702.js: "ANTHROPIC_AWS_BASE_URL:()=>Pa" | R17 |
| `ANTHROPIC_AWS_WORKSPACE_ID` | env-var | chunk-gw03y702.js: "ANTHROPIC_AWS_WORKSPACE_ID:()=>Ma" | R17 |
| `ANTHROPIC_BASE_URL` | env-var | chunk-gw03y702.js: "ANTHROPIC_BASE_URL:()=>pa" | R13 |
| `ANTHROPIC_BEDROCK_BASE_URL` | env-var | chunk-gw03y702.js: "ANTHROPIC_BEDROCK_BASE_URL:()=>ia" | R17 |
| `ANTHROPIC_BEDROCK_MANTLE_BASE_URL` | env-var | chunk-gw03y702.js: "ANTHROPIC_BEDROCK_MANTLE_BASE_URL:()=>la" | R17 |
| `ANTHROPIC_BEDROCK_REGION_PREFIX` | env-var | chunk-gw03y702.js: "ANTHROPIC_BEDROCK_REGION_PREFIX:()=>xa" | R17 |
| `ANTHROPIC_BEDROCK_SERVICE_TIER` | env-var | chunk-gw03y702.js: "ANTHROPIC_BEDROCK_SERVICE_TIER:()=>Na" | R17 |
| `ANTHROPIC_BETAS` | env-var | chunk-gw03y702.js: "ANTHROPIC_BETAS:()=>TM" | R40 |
| `ANTHROPIC_CONFIG_DIR` | env-var | chunk-gw03y702.js: "ANTHROPIC_CONFIG_DIR:()=>xc" | R12 |
| `ANTHROPIC_CUSTOM_HEADERS` | env-var | chunk-gw03y702.js: "ANTHROPIC_CUSTOM_HEADERS:()=>SM" | R40 |
| `ANTHROPIC_CUSTOM_MODEL_OPTION` | env-var | chunk-gw03y702.js: "ANTHROPIC_CUSTOM_MODEL_OPTION:()=>xP" | R26 |
| `ANTHROPIC_CUSTOM_MODEL_OPTION_DESCRIPTION` | env-var | chunk-gw03y702.js: "ANTHROPIC_CUSTOM_MODEL_OPTION_DESCRIPTION:()=>lP" | R26 |
| `ANTHROPIC_CUSTOM_MODEL_OPTION_NAME` | env-var | chunk-gw03y702.js: "ANTHROPIC_CUSTOM_MODEL_OPTION_NAME:()=>NP" | R26 |
| `ANTHROPIC_CUSTOM_MODEL_OPTION_SUPPORTED_CAPABILITIES` | env-var | chunk-48dbct1s.js: "capabilitiesEnvVar:"ANTHROPIC_CUSTOM_MODEL_OPTION_SUPPORTED_CAPABILITIES"" | R26 |
| `ANTHROPIC_DEFAULT_FABLE_MODEL` | env-var | chunk-gw03y702.js: "ANTHROPIC_DEFAULT_FABLE_MODEL:()=>EP" | R26 |
| `ANTHROPIC_DEFAULT_FABLE_MODEL_DESCRIPTION` | env-var | chunk-gw03y702.js: "ANTHROPIC_DEFAULT_FABLE_MODEL_DESCRIPTION:()=>eP" | R26 |
| `ANTHROPIC_DEFAULT_FABLE_MODEL_NAME` | env-var | chunk-gw03y702.js: "ANTHROPIC_DEFAULT_FABLE_MODEL_NAME:()=>rP" | R26 |
| `ANTHROPIC_DEFAULT_FABLE_MODEL_SUPPORTED_CAPABILITIES` | env-var | chunk-48dbct1s.js: "capabilitiesEnvVar:"ANTHROPIC_DEFAULT_FABLE_MODEL_SUPPORTED_CAPABILITIES"" | R26 |
| `ANTHROPIC_DEFAULT_HAIKU_MODEL` | env-var | chunk-gw03y702.js: "ANTHROPIC_DEFAULT_HAIKU_MODEL:()=>LP" | R26 |
| `ANTHROPIC_DEFAULT_HAIKU_MODEL_DESCRIPTION` | env-var | chunk-gw03y702.js: "ANTHROPIC_DEFAULT_HAIKU_MODEL_DESCRIPTION:()=>SP" | R26 |
| `ANTHROPIC_DEFAULT_HAIKU_MODEL_NAME` | env-var | chunk-gw03y702.js: "ANTHROPIC_DEFAULT_HAIKU_MODEL_NAME:()=>TP" | R26 |
| `ANTHROPIC_DEFAULT_HAIKU_MODEL_SUPPORTED_CAPABILITIES` | env-var | chunk-48dbct1s.js: "capabilitiesEnvVar:"ANTHROPIC_DEFAULT_HAIKU_MODEL_SUPPORTED_CAPABILITIES"" | R26 |
| `ANTHROPIC_DEFAULT_MODEL` | env-var | chunk-gw03y702.js: "ANTHROPIC_DEFAULT_MODEL:()=>_P" | R26 |
| `ANTHROPIC_DEFAULT_OPUS_MODEL` | env-var | chunk-gw03y702.js: "ANTHROPIC_DEFAULT_OPUS_MODEL:()=>sP" | R26 |
| `ANTHROPIC_DEFAULT_OPUS_MODEL_DESCRIPTION` | env-var | chunk-gw03y702.js: "ANTHROPIC_DEFAULT_OPUS_MODEL_DESCRIPTION:()=>CP" | R26 |
| `ANTHROPIC_DEFAULT_OPUS_MODEL_NAME` | env-var | chunk-gw03y702.js: "ANTHROPIC_DEFAULT_OPUS_MODEL_NAME:()=>nP" | R26 |
| `ANTHROPIC_DEFAULT_OPUS_MODEL_SUPPORTED_CAPABILITIES` | env-var | chunk-48dbct1s.js: "capabilitiesEnvVar:"ANTHROPIC_DEFAULT_OPUS_MODEL_SUPPORTED_CAPABILITIES"" | R26 |
| `ANTHROPIC_DEFAULT_SONNET_MODEL` | env-var | chunk-gw03y702.js: "ANTHROPIC_DEFAULT_SONNET_MODEL:()=>DP" | R26 |
| `ANTHROPIC_DEFAULT_SONNET_MODEL_DESCRIPTION` | env-var | chunk-gw03y702.js: "ANTHROPIC_DEFAULT_SONNET_MODEL_DESCRIPTION:()=>AP" | R26 |
| `ANTHROPIC_DEFAULT_SONNET_MODEL_NAME` | env-var | chunk-gw03y702.js: "ANTHROPIC_DEFAULT_SONNET_MODEL_NAME:()=>OP" | R26 |
| `ANTHROPIC_DEFAULT_SONNET_MODEL_SUPPORTED_CAPABILITIES` | env-var | chunk-48dbct1s.js: "capabilitiesEnvVar:"ANTHROPIC_DEFAULT_SONNET_MODEL_SUPPORTED_CAPABILITIES"" | R26 |
| `ANTHROPIC_FEDERATION_RULE_ID` | env-var | chunk-gw03y702.js: "ANTHROPIC_FEDERATION_RULE_ID:()=>A_" | R12 |
| `ANTHROPIC_FOUNDRY_API_KEY` | env-var | chunk-gw03y702.js: "ANTHROPIC_FOUNDRY_API_KEY:()=>Do" | R17 |
| `ANTHROPIC_FOUNDRY_AUTH_TOKEN` | env-var | chunk-gw03y702.js: "ANTHROPIC_FOUNDRY_AUTH_TOKEN:()=>Oo" | R17 |
| `ANTHROPIC_FOUNDRY_BASE_URL` | env-var | chunk-gw03y702.js: "ANTHROPIC_FOUNDRY_BASE_URL:()=>Fa" | R17 |
| `ANTHROPIC_FOUNDRY_RESOURCE` | env-var | chunk-gw03y702.js: "ANTHROPIC_FOUNDRY_RESOURCE:()=>da" | R17 |
| `ANTHROPIC_GOOGLE_CLOUD_BASE_URL` | env-var | chunk-gw03y702.js: "ANTHROPIC_GOOGLE_CLOUD_BASE_URL:()=>ba" | R17 |
| `ANTHROPIC_GOOGLE_CLOUD_LOCATION` | env-var | chunk-gw03y702.js: "ANTHROPIC_GOOGLE_CLOUD_LOCATION:()=>Ba" | R17 |
| `ANTHROPIC_GOOGLE_CLOUD_PROJECT` | env-var | chunk-gw03y702.js: "ANTHROPIC_GOOGLE_CLOUD_PROJECT:()=>aa" | R17 |
| `ANTHROPIC_GOOGLE_CLOUD_WORKSPACE_ID` | env-var | chunk-gw03y702.js: "ANTHROPIC_GOOGLE_CLOUD_WORKSPACE_ID:()=>ua" | R17 |
| `ANTHROPIC_IDENTITY_TOKEN_FILE` | env-var | chunk-gw03y702.js: "ANTHROPIC_IDENTITY_TOKEN_FILE:()=>L_" | R12 |
| `ANTHROPIC_MODEL` | env-var | chunk-gw03y702.js: "ANTHROPIC_MODEL:()=>oP" | R23 |
| `ANTHROPIC_ORGANIZATION_ID` | env-var | chunk-gw03y702.js: "ANTHROPIC_ORGANIZATION_ID:()=>S_" | R12 |
| `ANTHROPIC_PROFILE` | env-var | chunk-gw03y702.js: "ANTHROPIC_PROFILE:()=>R_" | R12 |
| `ANTHROPIC_SMALL_FAST_MODEL` | env-var | chunk-gw03y702.js: "ANTHROPIC_SMALL_FAST_MODEL:()=>tP" | R27 |
| `ANTHROPIC_SMALL_FAST_MODEL_AWS_REGION` | env-var | chunk-gw03y702.js: "ANTHROPIC_SMALL_FAST_MODEL_AWS_REGION:()=>Za" | R17 |
| `ANTHROPIC_UNIX_SOCKET` | env-var | chunk-gw03y702.js: "ANTHROPIC_UNIX_SOCKET:()=>Ja" | R13 |
| `ANTHROPIC_VERTEX_BASE_URL` | env-var | chunk-gw03y702.js: "ANTHROPIC_VERTEX_BASE_URL:()=>Ha" | R17 |
| `ANTHROPIC_VERTEX_PROJECT_ID` | env-var | chunk-gw03y702.js: "ANTHROPIC_VERTEX_PROJECT_ID:()=>Ga" | R17 |
| `ANTHROPIC_WORKSPACE_ID` | env-var | chunk-gw03y702.js: "ANTHROPIC_WORKSPACE_ID:()=>c_" | R12 |
| `AWS_ACCESS_KEY_ID` | env-var | chunk-gw03y702.js: "AWS_ACCESS_KEY_ID:()=>ya" | R17 |
| `AWS_BEARER_TOKEN_BEDROCK` | env-var | chunk-gw03y702.js: "AWS_BEARER_TOKEN_BEDROCK:()=>no" | R17 |
| `AWS_CA_BUNDLE` | env-var | chunk-gw03y702.js: "AWS_CA_BUNDLE:()=>YL" | R17 |
| `AWS_CONFIG_FILE` | env-var | chunk-gw03y702.js: "AWS_CONFIG_FILE:()=>Ya" | R17 |
| `AWS_CONTAINER_CREDENTIALS_FULL_URI` | env-var | chunk-gw03y702.js: "AWS_CONTAINER_CREDENTIALS_FULL_URI:()=>So" | R17 |
| `AWS_CONTAINER_CREDENTIALS_RELATIVE_URI` | env-var | chunk-gw03y702.js: "AWS_CONTAINER_CREDENTIALS_RELATIVE_URI:()=>To" | R17 |
| `AWS_DEFAULT_REGION` | env-var | chunk-gw03y702.js: "AWS_DEFAULT_REGION:()=>Ka" | R17 |
| `AWS_ENDPOINT_URL` | env-var | chunk-gw03y702.js: "AWS_ENDPOINT_URL:()=>wa" | R17 |
| `AWS_ENDPOINT_URL_BEDROCK` | env-var | chunk-gw03y702.js: "AWS_ENDPOINT_URL_BEDROCK:()=>ha" | R17 |
| `AWS_ENDPOINT_URL_BEDROCK_RUNTIME` | env-var | chunk-gw03y702.js: "AWS_ENDPOINT_URL_BEDROCK_RUNTIME:()=>Xa" | R17 |
| `AWS_ENDPOINT_URL_STS` | env-var | chunk-gw03y702.js: "AWS_ENDPOINT_URL_STS:()=>ka" | R17 |
| `AWS_LOGIN_CACHE_DIRECTORY` | env-var | chunk-w9g7xsyb.js: "process.env.AWS_LOGIN_CACHE_DIRECTORY" | R17 |
| `AWS_PROFILE` | env-var | chunk-gw03y702.js: "AWS_PROFILE:()=>Wa" | R17 |
| `AWS_REGION` | env-var | chunk-gw03y702.js: "AWS_REGION:()=>fa" | R17 |
| `AWS_ROLE_ARN` | env-var | chunk-gw03y702.js: "AWS_ROLE_ARN:()=>Lo" | R17 |
| `AWS_SECRET_ACCESS_KEY` | env-var | chunk-gw03y702.js: "AWS_SECRET_ACCESS_KEY:()=>va" | R17 |
| `AWS_SESSION_TOKEN` | env-var | chunk-gw03y702.js: "AWS_SESSION_TOKEN:()=>Va" | R17 |
| `AWS_SHARED_CREDENTIALS_FILE` | env-var | chunk-gw03y702.js: "AWS_SHARED_CREDENTIALS_FILE:()=>ga" | R17 |
| `AWS_USE_DUALSTACK_ENDPOINT` | env-var | chunk-apeq4vjx.js: ""AWS_USE_DUALSTACK_ENDPOINT","AWS_USE_FIPS_ENDPOINT"" | R17 |
| `AWS_USE_FIPS_ENDPOINT` | env-var | chunk-gw03y702.js: "AWS_USE_FIPS_ENDPOINT:()=>ja" | R17 |
| `AWS_WEB_IDENTITY_TOKEN_FILE` | env-var | chunk-gw03y702.js: "AWS_WEB_IDENTITY_TOKEN_FILE:()=>Ao" | R17 |
| `AZURE_ADDITIONALLY_ALLOWED_TENANTS` | env-var | chunk-fe0de598.js: "process.env.AZURE_ADDITIONALLY_ALLOWED_TENANTS" | R17 |
| `AZURE_AUTHORITY_HOST` | env-var | chunk-fe0de598.js: "process.env.AZURE_AUTHORITY_HOST" | R17 |
| `AZURE_CLIENT_CERTIFICATE_PASSWORD` | env-var | chunk-fe0de598.js: "process.env.AZURE_CLIENT_CERTIFICATE_PASSWORD" | R17 |
| `AZURE_CLIENT_CERTIFICATE_PATH` | env-var | chunk-fe0de598.js: "process.env.AZURE_CLIENT_CERTIFICATE_PATH" | R17 |
| `AZURE_CLIENT_ID` | env-var | chunk-fe0de598.js: "process.env.AZURE_CLIENT_ID" | R17 |
| `AZURE_CLIENT_SECRET` | env-var | chunk-fe0de598.js: "process.env.AZURE_CLIENT_SECRET" | R17 |
| `AZURE_CLIENT_SEND_CERTIFICATE_CHAIN` | env-var | chunk-fe0de598.js: "process.env.AZURE_CLIENT_SEND_CERTIFICATE_CHAIN" | R17 |
| `AZURE_FEDERATED_TOKEN_FILE` | env-var | chunk-fe0de598.js: "process.env.AZURE_FEDERATED_TOKEN_FILE" | R17 |
| `AZURE_IDENTITY_DISABLE_MULTITENANTAUTH` | env-var | chunk-fe0de598.js: "process.env.AZURE_IDENTITY_DISABLE_MULTITENANTAUTH" | R17 |
| `AZURE_PASSWORD` | env-var | chunk-fe0de598.js: "process.env.AZURE_PASSWORD" | R17 |
| `AZURE_POD_IDENTITY_AUTHORITY_HOST` | env-var | chunk-fe0de598.js: "process.env.AZURE_POD_IDENTITY_AUTHORITY_HOST" | R17 |
| `AZURE_REGIONAL_AUTHORITY_NAME` | env-var | chunk-fe0de598.js: "process.env.AZURE_REGIONAL_AUTHORITY_NAME" | R17 |
| `AZURE_TENANT_ID` | env-var | chunk-fe0de598.js: "process.env.AZURE_TENANT_ID" | R17 |
| `AZURE_TOKEN_CREDENTIALS` | env-var | chunk-fe0de598.js: "process.env.AZURE_TOKEN_CREDENTIALS" | R17 |
| `AZURE_USERNAME` | env-var | chunk-fe0de598.js: "process.env.AZURE_USERNAME" | R17 |
| `CLAUDE_CODE_3P_PROBE_WROTE_HAIKU_DEFAULT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_3P_PROBE_WROTE_HAIKU_DEFAULT:()=>pP" | R56 |
| `CLAUDE_CODE_3P_PROBE_WROTE_OPUS_DEFAULT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_3P_PROBE_WROTE_OPUS_DEFAULT:()=>RP" | R56 |
| `CLAUDE_CODE_3P_PROBE_WROTE_SONNET_DEFAULT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_3P_PROBE_WROTE_SONNET_DEFAULT:()=>cP" | R56 |
| `CLAUDE_CODE_3P_SEEDED_OPUS_DEFAULT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_3P_SEEDED_OPUS_DEFAULT:()=>IP" | R56 |
| `CLAUDE_CODE_3P_SEEDED_SONNET_DEFAULT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_3P_SEEDED_SONNET_DEFAULT:()=>UP" | R56 |
| `CLAUDE_CODE_ACCOUNT_TAGGED_ID` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ACCOUNT_TAGGED_ID:()=>U_" | R19 |
| `CLAUDE_CODE_ACCOUNT_UUID` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ACCOUNT_UUID:()=>p_" | R19 |
| `CLAUDE_CODE_ALLOW_OTHER_MODELS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ALLOW_OTHER_MODELS:()=>ZP" | R31 |
| `CLAUDE_CODE_ALWAYS_ENABLE_EFFORT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ALWAYS_ENABLE_EFFORT:()=>WP" | R35 |
| `CLAUDE_CODE_API_BASE_URL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_API_BASE_URL:()=>Ua" | R56 |
| `CLAUDE_CODE_API_KEY_FILE_DESCRIPTOR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_API_KEY_FILE_DESCRIPTOR:()=>xo" | R10 |
| `CLAUDE_CODE_API_KEY_HELPER_TTL_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_API_KEY_HELPER_TTL_MS:()=>o_" | R10 |
| `CLAUDE_CODE_AUTH_FAIL_EXIT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_AUTH_FAIL_EXIT_MS:()=>qo" | R56 |
| `CLAUDE_CODE_AWS_CHAIN_RESOLVE_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_AWS_CHAIN_RESOLVE_TIMEOUT_MS:()=>O_" | R17 |
| `CLAUDE_CODE_CERT_STORE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CERT_STORE:()=>OM" | R57 |
| `CLAUDE_CODE_CLIENT_CERT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CLIENT_CERT:()=>eM" | R57 |
| `CLAUDE_CODE_CLIENT_DATA_URL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CLIENT_DATA_URL:()=>jP" | R31 |
| `CLAUDE_CODE_CLIENT_KEY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CLIENT_KEY:()=>sM" | R57 |
| `CLAUDE_CODE_CLIENT_KEY_PASSPHRASE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CLIENT_KEY_PASSPHRASE:()=>nM" | R57 |
| `CLAUDE_CODE_CUSTOM_HEADERS_HELPER_TTL_MS` | env-var | strings 2.1.358: "It runs again in the background after 5 minutes (or CLAUDE_CODE_CUSTOM_HEADERS_HELPER_TTL_MS)" | R69 |
| `CLAUDE_CODE_CUSTOM_OAUTH_URL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_CUSTOM_OAUTH_URL:()=>Go" | R45 |
| `CLAUDE_CODE_DISABLE_1M_CONTEXT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_1M_CONTEXT:()=>VP" | R30 |
| `CLAUDE_CODE_DISABLE_ACCOUNT_DIALOG` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_ACCOUNT_DIALOG:()=>dr" | R70 |
| `CLAUDE_CODE_DISABLE_ADAPTIVE_THINKING` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_ADAPTIVE_THINKING:()=>Wr" | R38 |
| `CLAUDE_CODE_DISABLE_ADVISOR_TOOL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_ADVISOR_TOOL:()=>Yr" | R44 |
| `CLAUDE_CODE_DISABLE_AUTH_REFRESH_LOCK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_AUTH_REFRESH_LOCK:()=>kr" | R11 |
| `CLAUDE_CODE_DISABLE_BEDROCK_CONTENT_TYPE_DEFAULT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_BEDROCK_CONTENT_TYPE_DEFAULT:()=>oe" | R17 |
| `CLAUDE_CODE_DISABLE_BEDROCK_CONTENT_TYPE_GUARD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_BEDROCK_CONTENT_TYPE_GUARD:()=>te" | R17 |
| `CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS:()=>Re" | R40 |
| `CLAUDE_CODE_DISABLE_FAST_MODE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_FAST_MODE:()=>gP" | R39 |
| `CLAUDE_CODE_DISABLE_HTTPS_AGENT_KEEPING` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_HTTPS_AGENT_KEEPING:()=>QR" | R56 |
| `CLAUDE_CODE_DISABLE_LAUNCHER_SIGN_IN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_LAUNCHER_SIGN_IN:()=>Wo" | R19 |
| `CLAUDE_CODE_DISABLE_LEGACY_MODEL_REMAP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_LEGACY_MODEL_REMAP:()=>fP" | R29 |
| `CLAUDE_CODE_DISABLE_LOOPED_CROSS_CERT_DROP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_LOOPED_CROSS_CERT_DROP:()=>AM" | R56 |
| `CLAUDE_CODE_DISABLE_MTLS_RELOAD_ON_STALE_CONNECTION` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_MTLS_RELOAD_ON_STALE_CONNECTION:()=>CM" | R56 |
| `CLAUDE_CODE_DISABLE_POOLED_CONNECTION_IDLE_LIMIT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_POOLED_CONNECTION_IDLE_LIMIT:()=>zR" | R56 |
| `CLAUDE_CODE_DISABLE_PROXY_SCHEME_REPAIR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_PROXY_SCHEME_REPAIR:()=>DM" | R56 |
| `CLAUDE_CODE_DISABLE_REDIRECT_CHECK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_REDIRECT_CHECK:()=>Ee" | R56 |
| `CLAUDE_CODE_DISABLE_RESPONSE_COMPRESSION` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_RESPONSE_COMPRESSION:()=>YM" | R56 |
| `CLAUDE_CODE_DISABLE_SELF_NAMED_CERT_DROP` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_SELF_NAMED_CERT_DROP:()=>LM" | R56 |
| `CLAUDE_CODE_DISABLE_THINKING` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_THINKING:()=>xs" | R38 |
| `CLAUDE_CODE_DISABLE_ULTRATHINK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_ULTRATHINK:()=>ls" | R38 |
| `CLAUDE_CODE_DISABLE_UNKNOWN_MODEL_WINDOW_ENFORCEMENT` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_DISABLE_UNKNOWN_MODEL_WINDOW_ENFORCEMENT:()=>hP" | R30 |
| `CLAUDE_CODE_EFFORT_LEVEL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_EFFORT_LEVEL:()=>KP" | R35 |
| `CLAUDE_CODE_ENABLE_EXPERIMENTAL_ADVISOR_TOOL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_EXPERIMENTAL_ADVISOR_TOOL:()=>ds" | R44 |
| `CLAUDE_CODE_ENABLE_GATEWAY_MODEL_DISCOVERY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_GATEWAY_MODEL_DISCOVERY:()=>sB" | R21 |
| `CLAUDE_CODE_ENABLE_PROXY_AUTH_HELPER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ENABLE_PROXY_AUTH_HELPER:()=>__" | R57 |
| `CLAUDE_CODE_EXTRA_BODY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_EXTRA_BODY:()=>cM" | R40 |
| `CLAUDE_CODE_EXTRA_METADATA` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_EXTRA_METADATA:()=>RM" | R40 |
| `CLAUDE_CODE_FEDERATION_CACHE_DIR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FEDERATION_CACHE_DIR:()=>T_" | R56 |
| `CLAUDE_CODE_FORCE_WINDOWS_CREDMAN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FORCE_WINDOWS_CREDMAN:()=>eD" | R56 |
| `CLAUDE_CODE_FULL_SIGN_IN_LINK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_FULL_SIGN_IN_LINK:()=>mo" | R56 |
| `CLAUDE_CODE_GATEWAY_MODEL_DISCOVERY_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GATEWAY_MODEL_DISCOVERY_TIMEOUT_MS:()=>nB" | R21 |
| `CLAUDE_CODE_GATEWAY_TOKEN_FILE_DESCRIPTOR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GATEWAY_TOKEN_FILE_DESCRIPTOR:()=>lo" | R21 |
| `CLAUDE_CODE_GOOGLE_CREDENTIAL_HOSTS` | env-var | changelog 2.1.341: "set `CLAUDE_CODE_GOOGLE_CREDENTIAL_HOSTS` to its host in the environment" | R17 |
| `CLAUDE_CODE_GZIP_REQUEST_BODIES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GZIP_REQUEST_BODIES:()=>gM" | R56 |
| `CLAUDE_CODE_GZIP_REQUEST_BODY_BLOCKS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GZIP_REQUEST_BODY_BLOCKS:()=>wM" | R56 |
| `CLAUDE_CODE_GZIP_REQUEST_BODY_LEVEL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_GZIP_REQUEST_BODY_LEVEL:()=>VM" | R56 |
| `CLAUDE_CODE_HOST_AUTH_ASK_AT_START` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_AUTH_ASK_AT_START:()=>yo" | R19 |
| `CLAUDE_CODE_HOST_AUTH_ENV_VAR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_AUTH_ENV_VAR:()=>Vo" | R19 |
| `CLAUDE_CODE_HOST_AUTH_REFRESH_TIMEOUT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_AUTH_REFRESH_TIMEOUT_MS:()=>vo" | R19 |
| `CLAUDE_CODE_HOST_CREDS_FILE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_CREDS_FILE:()=>wo" | R19 |
| `CLAUDE_CODE_HOST_STARTED_TO_SIGN_IN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HOST_STARTED_TO_SIGN_IN:()=>Wp" | R19 |
| `CLAUDE_CODE_HTTP_PROXY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HTTP_PROXY:()=>EM" | R57 |
| `CLAUDE_CODE_HTTPS_PROXY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_HTTPS_PROXY:()=>rM" | R57 |
| `CLAUDE_CODE_INCREMENTAL_REQUEST_BODY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_INCREMENTAL_REQUEST_BODY:()=>hM" | R56 |
| `CLAUDE_CODE_KEEP_LAUNCH_SIGN_IN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_KEEP_LAUNCH_SIGN_IN:()=>PI" | R19 |
| `CLAUDE_CODE_LAUNCHER_RUNS_API_KEY_HELPER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_LAUNCHER_RUNS_API_KEY_HELPER:()=>Yo" | R10 |
| `CLAUDE_CODE_MAX_EFFORT_REMINDER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MAX_EFFORT_REMINDER:()=>YP" | R35 |
| `CLAUDE_CODE_MODEL_CAPABILITIES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MODEL_CAPABILITIES:()=>an" | R31 |
| `CLAUDE_CODE_MODEL_CATALOG` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MODEL_CATALOG:()=>XP" | R31 |
| `CLAUDE_CODE_MODEL_CATALOG_URL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MODEL_CATALOG_URL:()=>kP" | R31 |
| `CLAUDE_CODE_MODEL_NOBODY_CHOSE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_MODEL_NOBODY_CHOSE:()=>NI" | R56 |
| `CLAUDE_CODE_OAUTH_401_WAIT_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_OAUTH_401_WAIT_MS:()=>$o" | R11 |
| `CLAUDE_CODE_OAUTH_CLIENT_ID` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_OAUTH_CLIENT_ID:()=>uo" | R45 |
| `CLAUDE_CODE_OAUTH_REFRESH_TOKEN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_OAUTH_REFRESH_TOKEN:()=>Bo" | R11 |
| `CLAUDE_CODE_OAUTH_SCOPES` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_OAUTH_SCOPES:()=>Ho" | R11 |
| `CLAUDE_CODE_OAUTH_TOKEN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_OAUTH_TOKEN:()=>so" | R11 |
| `CLAUDE_CODE_OAUTH_TOKEN_FILE_DESCRIPTOR` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_OAUTH_TOKEN_FILE_DESCRIPTOR:()=>No" | R11 |
| `CLAUDE_CODE_ORGANIZATION_UUID` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_ORGANIZATION_UUID:()=>I_" | R19 |
| `CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST:()=>Qa" | R19 |
| `CLAUDE_CODE_PROXY_AUTH_HELPER_TTL_MS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PROXY_AUTH_HELPER_TTL_MS:()=>t_" | R57 |
| `CLAUDE_CODE_PROXY_RESOLVES_HOSTS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_PROXY_RESOLVES_HOSTS:()=>qa" | R57 |
| `CLAUDE_CODE_RATE_LIMIT_TIER` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_RATE_LIMIT_TIER:()=>N_" | R19 |
| `CLAUDE_CODE_SDK_HAS_HOST_AUTH_REFRESH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SDK_HAS_HOST_AUTH_REFRESH:()=>go" | R19 |
| `CLAUDE_CODE_SDK_HAS_OAUTH_REFRESH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SDK_HAS_OAUTH_REFRESH:()=>Fo" | R19 |
| `CLAUDE_CODE_SESSION_IDENTITY_TOKEN` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SESSION_IDENTITY_TOKEN:()=>Xo" | R56 |
| `CLAUDE_CODE_SIMULATE_PROXY_USAGE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SIMULATE_PROXY_USAGE:()=>$a" | R56 |
| `CLAUDE_CODE_SKIP_ANTHROPIC_AWS_AUTH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SKIP_ANTHROPIC_AWS_AUTH:()=>s_" | R17 |
| `CLAUDE_CODE_SKIP_ANTHROPIC_GOOGLE_CLOUD_AUTH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SKIP_ANTHROPIC_GOOGLE_CLOUD_AUTH:()=>n_" | R17 |
| `CLAUDE_CODE_SKIP_AWS_CRED_CACHE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SKIP_AWS_CRED_CACHE:()=>D_" | R17 |
| `CLAUDE_CODE_SKIP_BEDROCK_AUTH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SKIP_BEDROCK_AUTH:()=>E_" | R17 |
| `CLAUDE_CODE_SKIP_FAST_MODE_NETWORK_ERRORS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SKIP_FAST_MODE_NETWORK_ERRORS:()=>yP" | R39 |
| `CLAUDE_CODE_SKIP_FAST_MODE_ORG_CHECK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SKIP_FAST_MODE_ORG_CHECK:()=>vP" | R39 |
| `CLAUDE_CODE_SKIP_FOUNDRY_AUTH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SKIP_FOUNDRY_AUTH:()=>e_" | R17 |
| `CLAUDE_CODE_SKIP_MANTLE_AUTH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SKIP_MANTLE_AUTH:()=>C_" | R17 |
| `CLAUDE_CODE_SKIP_MODEL_ACCESS_MEMORY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SKIP_MODEL_ACCESS_MEMORY:()=>iP" | R29 |
| `CLAUDE_CODE_SKIP_VERTEX_AUTH` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SKIP_VERTEX_AUTH:()=>r_" | R17 |
| `CLAUDE_CODE_SUBSCRIPTION_TYPE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_SUBSCRIPTION_TYPE:()=>x_" | R19 |
| `CLAUDE_CODE_USE_ANTHROPIC_AWS` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_USE_ANTHROPIC_AWS:()=>Sa" | R17 |
| `CLAUDE_CODE_USE_ANTHROPIC_GOOGLE_CLOUD` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_USE_ANTHROPIC_GOOGLE_CLOUD:()=>ca" | R17 |
| `CLAUDE_CODE_USE_BEDROCK` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_USE_BEDROCK:()=>Aa" | R17 |
| `CLAUDE_CODE_USE_FOUNDRY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_USE_FOUNDRY:()=>Ta" | R17 |
| `CLAUDE_CODE_USE_GATEWAY` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_USE_GATEWAY:()=>Abl" | R21 |
| `CLAUDE_CODE_USE_MANTLE` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_USE_MANTLE:()=>Ra" | R17 |
| `CLAUDE_CODE_USE_VERTEX` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_USE_VERTEX:()=>La" | R17 |
| `CLAUDE_CODE_USER_EMAIL` | env-var | chunk-gw03y702.js: "CLAUDE_CODE_USER_EMAIL:()=>i_" | R56 |
| `CLAUDE_LOCAL_OAUTH_API_BASE` | env-var | chunk-gw03y702.js: "CLAUDE_LOCAL_OAUTH_API_BASE:()=>Jo" | R45 |
| `CLAUDE_LOCAL_OAUTH_APPS_BASE` | env-var | chunk-gw03y702.js: "CLAUDE_LOCAL_OAUTH_APPS_BASE:()=>Qo" | R45 |
| `CLAUDE_LOCAL_OAUTH_CONSOLE_BASE` | env-var | chunk-gw03y702.js: "CLAUDE_LOCAL_OAUTH_CONSOLE_BASE:()=>zo" | R45 |
| `CLAUDE_SECURESTORAGE_CONFIG_DIR` | env-var | chunk-gw03y702.js: "CLAUDE_SECURESTORAGE_CONFIG_DIR:()=>QI" | R56 |
| `CLOUD_ML_REGION` | env-var | chunk-gw03y702.js: "CLOUD_ML_REGION:()=>ma" | R17 |
| `CLOUDSDK_ACTIVE_CONFIG_NAME` | env-var | chunk-gw03y702.js: "CLOUDSDK_ACTIVE_CONFIG_NAME:()=>oc" | R17 |
| `CLOUDSDK_AUTH_ACCESS_TOKEN` | env-var | chunk-gw03y702.js: "CLOUDSDK_AUTH_ACCESS_TOKEN:()=>co" | R17 |
| `CLOUDSDK_CONFIG` | env-var | chunk-gw03y702.js: "CLOUDSDK_CONFIG:()=>qS" | R17 |
| `CLOUDSDK_CORE_CUSTOM_CA_CERTS_FILE` | env-var | chunk-gw03y702.js: "CLOUDSDK_CORE_CUSTOM_CA_CERTS_FILE:()=>KL" | R17 |
| `DETECT_GCP_RETRIES` | env-var | chunk-8122j025.js: "process.env.DETECT_GCP_RETRIES" | R17 |
| `DISABLE_COST_WARNINGS` | env-var | chunk-gw03y702.js: "DISABLE_COST_WARNINGS:()=>KO" | R56 |
| `DISABLE_EXTRA_USAGE_COMMAND` | env-var | chunk-gw03y702.js: "DISABLE_EXTRA_USAGE_COMMAND:()=>gO" | R43 |
| `DISABLE_INTERLEAVED_THINKING` | env-var | chunk-gw03y702.js: "DISABLE_INTERLEAVED_THINKING:()=>wO" | R38 |
| `DISABLE_LOGIN_COMMAND` | env-var | chunk-gw03y702.js: "DISABLE_LOGIN_COMMAND:()=>hO" | R16 |
| `DISABLE_LOGOUT_COMMAND` | env-var | chunk-gw03y702.js: "DISABLE_LOGOUT_COMMAND:()=>XO" | R16 |
| `DISABLE_UPGRADE_COMMAND` | env-var | chunk-gw03y702.js: "DISABLE_UPGRADE_COMMAND:()=>oA" | R43 |
| `GCLOUD_PROJECT` | env-var | chunk-gw03y702.js: "GCLOUD_PROJECT:()=>ZS" | R17 |
| `GOOGLE_APPLICATION_CREDENTIALS` | env-var | chunk-gw03y702.js: "GOOGLE_APPLICATION_CREDENTIALS:()=>JS" | R17 |
| `GOOGLE_CLOUD_PROJECT` | env-var | chunk-gw03y702.js: "GOOGLE_CLOUD_PROJECT:()=>jS" | R17 |
| `GOOGLE_CLOUD_QUOTA_PROJECT` | env-var | chunk-8122j025.js: "process.env.GOOGLE_CLOUD_QUOTA_PROJECT" | R17 |
| `HTTP_PROXY` | env-var | chunk-gw03y702.js: "HTTP_PROXY:()=>JP" | R57 |
| `HTTPS_PROXY` | env-var | chunk-gw03y702.js: "HTTPS_PROXY:()=>QP" | R57 |
| `MAX_THINKING_TOKENS` | env-var | chunk-gw03y702.js: "MAX_THINKING_TOKENS:()=>aM" | R38 |
| `NO_PROXY` | env-var | chunk-gw03y702.js: "NO_PROXY:()=>zP" | R57 |
| `NODE_EXTRA_CA_CERTS` | env-var | chunk-gw03y702.js: "NODE_EXTRA_CA_CERTS:()=>GL" | R57 |
| `SSL_CERT_DIR` | env-var | chunk-gw03y702.js: "SSL_CERT_DIR:()=>FL" | R57 |
| `SSL_CERT_FILE` | env-var | chunk-gw03y702.js: "SSL_CERT_FILE:()=>mL" | R57 |
| `USE_LOCAL_OAUTH` | env-var | chunk-gw03y702.js: "USE_LOCAL_OAUTH:()=>jo" | R45 |
| `USE_STAGING_OAUTH` | env-var | chunk-gw03y702.js: "USE_STAGING_OAUTH:()=>Zo" | R45 |
| `VERTEX_REGION_CLAUDE_3_5_HAIKU` | env-var | chunk-wtg44rwx.js: "VERTEX_REGION_CLAUDE_3_5_HAIKU" | R17 |
| `VERTEX_REGION_CLAUDE_3_5_SONNET` | env-var | chunk-wtg44rwx.js: "VERTEX_REGION_CLAUDE_3_5_SONNET" | R17 |
| `VERTEX_REGION_CLAUDE_3_7_SONNET` | env-var | chunk-wtg44rwx.js: "VERTEX_REGION_CLAUDE_3_7_SONNET" | R17 |
| `VERTEX_REGION_CLAUDE_4_0_OPUS` | env-var | chunk-wtg44rwx.js: "VERTEX_REGION_CLAUDE_4_0_OPUS" | R17 |
| `VERTEX_REGION_CLAUDE_4_0_SONNET` | env-var | chunk-wtg44rwx.js: "VERTEX_REGION_CLAUDE_4_0_SONNET" | R17 |
| `VERTEX_REGION_CLAUDE_4_1_OPUS` | env-var | chunk-wtg44rwx.js: "VERTEX_REGION_CLAUDE_4_1_OPUS" | R17 |
| `VERTEX_REGION_CLAUDE_4_5_OPUS` | env-var | chunk-wtg44rwx.js: "VERTEX_REGION_CLAUDE_4_5_OPUS" | R17 |
| `VERTEX_REGION_CLAUDE_4_5_SONNET` | env-var | chunk-wtg44rwx.js: "VERTEX_REGION_CLAUDE_4_5_SONNET" | R17 |
| `VERTEX_REGION_CLAUDE_4_6_OPUS` | env-var | chunk-wtg44rwx.js: "VERTEX_REGION_CLAUDE_4_6_OPUS" | R17 |
| `VERTEX_REGION_CLAUDE_4_6_SONNET` | env-var | chunk-wtg44rwx.js: "VERTEX_REGION_CLAUDE_4_6_SONNET" | R17 |
| `VERTEX_REGION_CLAUDE_4_7_OPUS` | env-var | chunk-wtg44rwx.js: "VERTEX_REGION_CLAUDE_4_7_OPUS" | R17 |
| `VERTEX_REGION_CLAUDE_4_8_OPUS` | env-var | chunk-wtg44rwx.js: "VERTEX_REGION_CLAUDE_4_8_OPUS" | R17 |
| `VERTEX_REGION_CLAUDE_5_5_OPUS` | env-var | chunk-wtg44rwx.js: "VERTEX_REGION_CLAUDE_5_5_OPUS" | R17 |
| `VERTEX_REGION_CLAUDE_5_5_SONNET` | env-var | chunk-wtg44rwx.js: "VERTEX_REGION_CLAUDE_5_5_SONNET" | R17 |
| `VERTEX_REGION_CLAUDE_5_6_OPUS` | env-var | changelog 2.1.354: "unless `VERTEX_REGION_CLAUDE_5_6_OPUS` or `VERTEX_REGION_CLAUDE_5_6_SONNET` is set" | R17 |
| `VERTEX_REGION_CLAUDE_5_6_SONNET` | env-var | changelog 2.1.354: "unless `VERTEX_REGION_CLAUDE_5_6_OPUS` or `VERTEX_REGION_CLAUDE_5_6_SONNET` is set" | R17 |
| `VERTEX_REGION_CLAUDE_5_OPUS` | env-var | chunk-wtg44rwx.js: "VERTEX_REGION_CLAUDE_5_OPUS" | R17 |
| `VERTEX_REGION_CLAUDE_5_SONNET` | env-var | chunk-wtg44rwx.js: "VERTEX_REGION_CLAUDE_5_SONNET" | R17 |
| `VERTEX_REGION_CLAUDE_FABLE_5` | env-var | chunk-wtg44rwx.js: "VERTEX_REGION_CLAUDE_FABLE_5" | R17 |
| `VERTEX_REGION_CLAUDE_FABLE_5_1` | env-var | chunk-wtg44rwx.js: "VERTEX_REGION_CLAUDE_FABLE_5_1" | R17 |
| `VERTEX_REGION_CLAUDE_FABLE_5_2` | env-var | chunk-wtg44rwx.js: "VERTEX_REGION_CLAUDE_FABLE_5_2" | R17 |
| `VERTEX_REGION_CLAUDE_HAIKU_4_5` | env-var | chunk-wtg44rwx.js: "VERTEX_REGION_CLAUDE_HAIKU_4_5" | R17 |
| `VERTEX_REGION_CLAUDE_HAIKU_5_5` | env-var | chunk-wtg44rwx.js: "VERTEX_REGION_CLAUDE_HAIKU_5_5" | R17 |
| `customHeadersHelper failed:` | other | strings 2.1.358: "customHeadersHelper failed: it printed an invalid HTTP header name or value" | R69 |
| `Do you want to use this API key?` | other | chunk-nc8spxrb.js: "children:"Do you want to use this API key?"" | R9 |
| `Not logged in · Please run /login` | other | chunk-apeq4vjx.js: "GXs="Not logged in \xB7 Please run /login"" | R14 |
| `to make {to} your default.` | other | chunk-95501bc6.js: "HT="Press `{key}` to make {to} your default."" | R73 |
| `Select login method:` | other | chunk-qs179zhm.js: "children:"Select login method:"" | R6 |
| `Set model to` | other | chunk-apeq4vjx.js: "i6e="Set model to ",a6e=" and saved as your default for new sessions"" | R25 |
| `so it assumes a context window of` | other | chunk-dwrsmw7f.js: "so it assumes a context window of ${ir(d)} tokens" | R30 |
| `Successfully logged out from your Anthropic account.` | other | chunk-7v9jayet.js: "var s="Successfully logged out from your Anthropic account."" | R4 |
| `Switch model?` | other | chunk-7efwbsvy.js: "Et=At?"Switch model?":"Change effort level?"" | R24 |
| `This session belongs to another account` | other | strings 2.1.358: "This session belongs to another account. Send a message to see your options." | R70 |
| `will be retired on` | other | chunk-48dbct1s.js: "s=o.copy.isPast?"was retired on":"will be retired on"" | R72 |

## Completeness

Searched on 2026-12-18 in the `modules/` folder of the reference build 2.1.337, with the commands of the root spec. Every count equals the root spec's count of 2026-12-18.

- `option`: 124 registrations and 121 option-class lines. F04 takes 13 root options (`--model`, `--effort`, `--betas`, `--fast-mode`, `--thinking`, `--max-thinking-tokens`, `--include-unsupported-models`, `--launch-model-request`, `--client-data-url`, `--allow-other-models`, `--advisor`, `--enable-auth-status`, `--host-auth-is-org-sign-in`) and the 9 options of the `auth` subcommands. The `--model` and `--effort` registrations of other subcommands (the agent view, `eval`, `auto-mode critique`) and `--judge-model` belong to the families of those subcommands.
- `subcommand`: 77 registrations. F04 takes `auth`, `auth login`, `auth logout`, `auth status` and `setup-token`. `gateway`, `xaa`, `xaa login` and the MCP server `login <name>` and `logout <name>` are not F04's (F14, F11).
- `slash-command`: 101 names, plus the descriptors whose name is a variable, found by reading `chunk-apeq4vjx.js`: `name:xht` (`low-priority`, defined in `chunk-vxc4zt44.js`) and `name:gte` (`limit-reset`). F04 takes 17. `/privacy-settings`, `/passes` and `/access` are left to F14 (spec D9), `/config` to F09.
- `keybinding-action`: 178 strings. None is F04's: `chat:modelPicker`, `chat:fastMode`, `chat:thinkingToggle`, `chat:increaseEffort`, `chat:decreaseEffort`, `chat:defaultToNewerModel`, `modelPicker:*`, `effortSlider:*` and `settings:fixUsage` are F02's (keybindings and their actions).
- `setting-key`: 237 members. F04 takes 27. `fallbackModel` is F05's; `promptCacheTtl`, `showThinkingSummaries`, `ultracode`, `proxyAuthHelper`, `otelHeadersHelper`, `allowedAdminConsoleOrgUUIDs`, `allowNestedModelAccessUnderForceLogin` and `gatewayInternalNetworks` are left to the families of their features.
- `env-var`: 1427 registry names and 390 `process.env` names (1547 distinct). F04 takes 169, chosen by the reading of spec D11: every name was filtered by the words `ANTHROPIC`, `MODEL`, `EFFORT`, `THINK`, `FAST`, `BEDROCK`, `VERTEX`, `FOUNDRY`, `MANTLE`, `AWS`, `AZURE`, `GCP`, `GOOGLE`, `GCLOUD`, `CLOUDSDK`, `CLOUD_ML`, `OAUTH`, `API_KEY`, `AUTH`, `TOKEN`, `LOGIN`, `LOGOUT`, `USAGE`, `ORG`, `ACCOUNT`, `SUBSCRIPTION`, `PROVIDER`, `BETA`, `1M`, `ADVISOR`, `CATALOG`, `CLIENT_DATA` and `GATEWAY`, and the hits were read one by one.
- `hook-event`: 35 names. None is F04's.
- `tool`: 52 files and 93 definitions. None is F04's; the advisor is a server-side tool with no definition here (R44). `tool-input-key` was not read for F04, because F04 owns no tool.
- `message-subtype`: 83 and 5 (87 items). All are F01's (f01/R34 and f01/R44 hold the Model and sign-in records).
- `control-subtype`: 111 and 177. None is F04's: `set_model`, `set_max_thinking_tokens`, `list_models`, `get_usage`, `claude_authenticate`, `claude_oauth_callback`, `claude_oauth_wait_for_completion`, `oauth_token_refresh` and `host_auth_token_refresh` are F11's.
- `other`: the Login panel's title, the environment-key question, the no-credential refusal, the switch question, the `/model` result row, the logout line and the unknown-Model warning, read in the chunks named in their rows.

Not reached:

- Filter hits left to other families, by the reading of spec D11: the Model and effort variables of sub-agents, workflows, background work and auto mode (`CLAUDE_CODE_SUBAGENT_*`, `CLAUDE_CODE_WORKFLOW_SUBAGENT_MODEL`, `CLAUDE_CODE_COORDINATOR_FORCE_WORKER_INHERIT_MODEL`, `CLAUDE_CODE_BG_CLASSIFIER_MODEL`, `CLAUDE_CODE_AUTO_MODE_MODEL`, `CLAUDE_CODE_USER_DELEGATED_SESSION_*`, `CLAUDE_BG_*`); the remote, bridge, runner and gateway variables (`CLAUDE_BRIDGE_*`, `CCR_*`, `CLAUDE_CODE_SESSION_ACCESS_TOKEN`, `CLAUDE_CODE_SESSIONS_OAUTH_TOKEN`, `CLAUDE_CODE_SDK_HAS_SESSIONS_OAUTH_REFRESH`, `CLAUDE_SESSION_INGRESS_TOKEN_FILE`, `CLAUDE_TRUSTED_DEVICE_TOKEN`, `SELF_HOSTED_RUNNER_*`, `CLAUDE_GATEWAY_*`, `CLAUDE_CODE_GATEWAY_HINT_HEADERS`, `CLAUDE_CODE_HOST_GATEWAY_LINEAGE`, `CLAUDE_CODE_AUTH_FAIL_EXIT_MS`, `CLAUDE_CODE_REMOTE_TOOLS_PIN_STORED_LOGIN`); the overload fallback, retries, the stream watchdog, output limits and prompt caching (`FALLBACK_FOR_ALL_PRIMARY_MODELS`, `CLAUDE_ENABLE_BYTE_WATCHDOG_BEDROCK`, `ENABLE_PROMPT_CACHING_1H_BEDROCK`, `CLAUDE_CODE_RETRY_WATCHDOG_*`, `CLAUDE_CODE_MAX_OUTPUT_TOKENS`, `CLAUDE_CODE_FILE_READ_MAX_OUTPUT_TOKENS`, `CLAUDE_CODE_BLOCKING_LIMIT_OVERRIDE`); context and compaction (`CLAUDE_CODE_MAX_CONTEXT_TOKENS`, `CLAUDE_CODE_IDLE_*`, `CLAUDE_CODE_RESUME_TOKEN_THRESHOLD`, `CLAUDE_CODE_TOTAL_TOKENS_REMINDER*`, `CLAUDE_CODE_ENABLE_TOKEN_USAGE_ATTACHMENT`); thinking display (`CLAUDE_CODE_THINKING_DISPLAY_UPDATES`, `CLAUDE_CODE_THINKING_RESUMPTION`, `CLAUDE_CODE_FIRST_CALL_THINKING_TITLES`, `CLAUDE_CODE_DISABLE_REPLAYED_THINKING_PROBE`); MCP, git hosting and telemetry (`MCP_*`, `MAX_MCP_OUTPUT_TOKENS`, `GH_*`, `GITHUB_*`, `OTEL_*`, `BETA_TRACING_ENDPOINT`, `ENABLE_BETA_TRACING_DETAILED`, `ENABLE_ENHANCED_TELEMETRY_BETA`, `CLAUDE_CODE_ENHANCED_TELEMETRY_BETA`, `DEBUG_AUTH`); the platform detection names (`AWS_EXECUTION_ENV`, `AWS_LAMBDA_*`, `AZURE_FUNCTIONS_ENVIRONMENT`, `GOOGLE_CLOUD_WORKSTATIONS`); proxies and sockets (`AGENT_PROXY_AUTH_TOKEN`, `CLAUDE_CODE_ENABLE_PROXY_AUTH_HELPER`, `CLAUDE_CODE_PROXY_AUTH_HELPER_TTL_MS`, `GIT_HTTP_PROXY_AUTHMETHOD`, `SSH_AUTH_SOCK`, `CLAUDE_CODE_WEBSOCKET_AUTH_FILE_DESCRIPTOR`, `CLAUDE_CODE_MESSAGING_TOKEN`); and names of other features that only contain a filter word (`CLAUDE_CODE_ARTIFACT*`, `CLAUDE_CODE_DESIGN_OAUTH_CLIENT_ID`, `CLAUDE_CODE_CHROME_MCP_ORG_DENIED`, `CLAUDE_CODE_DISABLE_ORG_MEMORY`, `CLAUDE_CODE_PLAN_*`, `CLAUDE_CODE_DISABLE_ACCOUNT_DIALOG`, `CLAUDE_CODE_SIMULATE_PROXY_USAGE`, `CLAUDE_CODE_HFI_BEARER_TOKEN`, `CLAUDE_CODE_PLAIN_DELTA_FAST_PATH`, `CLAUDE_CODE_WEB_SEARCH_FAST_ARG`, `CLAUDE_CODE_DISABLE_EXPLORE_PLAN_AGENTS`, `CLAUDE_CODE_TOOL_MEMORY_LIMIT`, `CLAUDE_CODE_DESKTOP_WORKFLOW_LIMIT_WAIT`, `CLAUDE_CODE_DISABLE_POOLED_CONNECTION_IDLE_LIMIT`, `CLAUDE_CODE_RUNNER_MODEL_SOCKET`, `CLAUDE_CODE_HOST_SKILL_CATALOG`, `CLAUDE_CODE_ARTIFACT_TYPE_CATALOG`, `ULTRAPLAN_PROMPT_FILE`, `CLAUDE_CODE_WORKFLOW_SIZE_WARNING_TOKENS`, `OTEL_*_LIMIT`).
- Names without a filter word whose effect may be F04's (for example `CLAUDE_CODE_HOST_CREDS_FILE`, `CLAUDE_CODE_KEEP_LAUNCH_SIGN_IN` or `CLAUDE_CODE_EXTRA_BODY`) were not read one by one.
- The nested members of `modelPicker` and `modelSettings` were not listed as items; the member search returns only their top-level keys.
- The `/usage` panel's internals and the reference's signed-in states were not read; they stay unmeasured until the end-of-parity pass (product-parity/D35).
- The final review of 2026-12-18 compared every name the searches print, and every boundary item, with the fifteen surface lists (product-parity D47). It added 56 rows here (1 `setting-key`, 55 `env-var`) under R19, R40, R41, R43, R54, R56, R57. Names that are no product item are listed in [not-product-items.md](../../2026-12-17-product-parity/research/not-product-items.md) of the root spec.
- Reading of 2027-01-01 against 2.1.358 (product-parity D50), from its changelog and the strings of its executable: 5 new items of 2.1.358 (`--allow-account-switch`, `customHeadersHelper`, `lockedEffortLevel`, `CLAUDE_CODE_CUSTOM_HEADERS_HELPER_TTL_MS`, `CLAUDE_CODE_GOOGLE_CREDENTIAL_HOSTS`), two region variables for the 5.6 Models, and `inferenceIdpOidc`, which 2.1.337 holds for the desktop app only. The same reading added 27 variables of 2.1.337 that the searches print only as part of a longer name or a list: 21 `VERTEX_REGION_CLAUDE_*`, `AWS_USE_DUALSTACK_ENDPOINT` and five `*_SUPPORTED_CAPABILITIES`. It gave `CLAUDE_CODE_BLOCKING_LIMIT_OVERRIDE` to F07, because it is read in the compaction threshold (`chunk-apeq4vjx.js`, `N5`).
