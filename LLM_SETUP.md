# LLM Configuration Guide

> **v1.2 note:** classification persists training records when consent is granted
> (opt-in by default). Images and results remain in operational history even
> without training consent, until deleted. See
> [`docs/DATA_PIPELINE.md`](docs/DATA_PIPELINE.md) for the record schema and
> privacy switches. Self-hosted models are supported without an API key, images
> are downscaled server-side (`LLM_MAX_IMAGE_EDGE`) and hybrid-reasoning models
> can have their thinking block switched off (`LLM_DISABLE_THINKING`).

## Supported Providers

### 1. OpenAI (Recommended)

**Setup:**
```bash
export LLM_POOL_ENABLED=0                 # single endpoint, not the optional pool
export LLM_PROVIDER=openai
export LLM_API_KEY=sk-your-openai-api-key
export LLM_MODEL=gpt-4o
```

**Models:**
- `gpt-4o` - Latest multimodal model (recommended)
- `gpt-4-turbo` - Fast and accurate
- `gpt-4-vision-preview` - Vision-enabled GPT-4

**Pricing:** depends on the selected provider, model, image size and current
provider terms. Check the provider before operating a public service.

---

### Native Anthropic and Google protocols

These protocols are not implemented. Setting `LLM_PROVIDER=anthropic` or
`LLM_PROVIDER=google` fails during startup. If a provider offers an
OpenAI-compatible API or gateway, use `LLM_PROVIDER=openai` and configure
`LLM_BASE_URL`, the model and the appropriate key for that gateway.

---

### 4. Self-Hosted / Custom Endpoint

For running your own model (e.g., using Ollama, vLLM, llama.cpp, Unsloth
Studio or other OpenAI-compatible servers):

**Setup:**
```bash
export LLM_POOL_ENABLED=0                 # single endpoint, not the optional pool
export LLM_PROVIDER=openai
export LLM_API_KEY=your-local-api-key     # optional for most local servers
export LLM_BASE_URL=http://localhost:8000/v1
export LLM_MODEL=your-model-name
```

Port `8000` here belongs to an independent model inference service, not the
EcoRight consumer frontend (`8086`) or backend/API/admin service (`3006`).
Keep the model URL set to the actual model server's port.

**Compatible Solutions:**
- [Ollama](https://ollama.ai/) with OpenAI compatibility
- [vLLM](https://github.com/vllm-project/vllm)
- [LocalAI](https://localai.io/)
- Unsloth Studio / llama.cpp server
- Any OpenAI API-compatible server

#### Recommended `.env` for a local multimodal model

Any vision-capable model served through an OpenAI-compatible API can be used.
The example below uses `unsloth/Qwen3.6-35B-A3B-GGUF` with the `UD-Q4_K_XL`
quantization in Unsloth Studio. Enable image input on the server and use the
model ID it exposes. Keep your endpoint and credentials in `.env` — **never**
in code or in a committed file:

```bash
# .env  (git-ignored; .env.example is the committed template)
LLM_POOL_ENABLED=0
LLM_PROVIDER=openai
LLM_BASE_URL=http://192.168.1.100:8888/v1
LLM_API_KEY=sk-...                       # the key the server issued
LLM_MODEL=unsloth/Qwen3.6-35B-A3B-GGUF:UD-Q4_K_XL
LLM_MAX_TOKENS=3072
LLM_MAX_IMAGE_EDGE=768
LLM_DISABLE_THINKING=true
LLM_TIMEOUT=120
```

Why each setting matters for a local model:

| Variable | Why |
| --- | --- |
| `LLM_BASE_URL` | Points the OpenAI client at the local `/v1` endpoint instead of api.openai.com. |
| `LLM_API_KEY` | Local servers often require *a* key but accept any value; it is sent as `Authorization: Bearer …`. |
| `LLM_MODEL` | Must match the id the server lists at `GET /v1/models`. Unsloth Studio accepts `id:quant`, e.g. `unsloth/Qwen3.6-35B-A3B-GGUF:UD-Q4_K_XL`. |
| `LLM_MAX_IMAGE_EDGE` | Downscales photos before sending (1080×2280 → 768 px long edge). An 8k-context server cannot take a full phone photo. |
| `LLM_DISABLE_THINKING` | Sends `chat_template_kwargs: {"enable_thinking": false}`. Without it, Qwen3-style models spend most of `max_tokens` on a thinking block and the JSON answer gets cut off (`EOF while parsing a list`). |
| `LLM_MAX_TOKENS` | Must cover the four-language JSON result; 3072 is comfortable once thinking is off. |
| `LLM_TIMEOUT` | 35B models on CPU/consumer GPUs need 10–60 s per image; 120 s avoids spurious timeouts. |

Verify the model before wiring it in:

```bash
# 1. It is reachable and lists a vision-capable model
curl -s -H "Authorization: Bearer $LLM_API_KEY" \
  "$LLM_BASE_URL/models" | head -c 400

# 2. It really accepts images (a text-only server answers
#    "started without the vision encoder")
curl -s -X POST "$LLM_BASE_URL/chat/completions" \
  -H "Authorization: Bearer $LLM_API_KEY" -H "Content-Type: application/json" \
  -d '{"model":"'"$LLM_MODEL"'","messages":[{"role":"user","content":[
       {"type":"text","text":"What is this?"},
       {"type":"image_url","image_url":{"url":"data:image/jpeg;base64,'"$(base64 -i photo.jpg)"'"}}]}]}'

# 3. The whole pipeline
curl -X POST "http://localhost:3006/api/classify?lang=ta" -F "image=@photo.jpg"
```

How the server picks the configuration up:

- `./start-services.sh` sources `.env` before launching the binary, so editing
  `.env` + `./start-services.sh restart` is all that is needed. Only source an
  `.env` you created and reviewed: shell input can execute commands.
- Running the binary by hand needs the same export, e.g.
  `set -a; . ./.env; set +a; cargo run -p ecoright-api` (trusted `.env` only).
  The Rust executable does not auto-load `.env`.
- A shell `export` overrides `.env` only if it is set *after* sourcing; keep one
  source of truth (`.env`) to avoid surprises.


---

## Quick Start

### Option 1: Direct Environment Variables

```bash
# OpenAI example
export LLM_POOL_ENABLED=0                 # single endpoint, not the optional pool
export LLM_PROVIDER=openai
export LLM_API_KEY=sk-xxx
export LLM_MODEL=gpt-4o

# Run server
cargo run --release -p ecoright-api
```

### Option 2: Using .env File

```bash
# Copy example file
cp .env.example .env

# Edit .env with your API key
nano .env

# The launcher loads your trusted .env; the Rust binary does not auto-load it
./start-services.sh
```

---

## Testing the Configuration

Once configured, test with:

```bash
# Test health endpoint
curl http://localhost:3006/health

# Upload and classify an image
curl -X POST http://localhost:3006/api/classify \
  -F "image=@your-image.jpg" \
  -F "text=What is this waste?"
```

You should see real classification results instead of the mock "plastic bottle".

---

## Troubleshooting

### API Key Not Set
```
Error: API key is required for provider OpenAi. Set LLM_API_KEY environment variable.
```

**Fix:** Set your API key — or, for a self-hosted server, set `LLM_BASE_URL`
and leave `LLM_API_KEY` empty:
```bash
export LLM_API_KEY=your-key-here
# or
export LLM_BASE_URL=http://192.168.1.100:8888/v1
```

### `Invalid response format: JSON parse error: EOF while parsing a list`
The model ran out of `max_tokens` mid-JSON. On hybrid-reasoning models this is
almost always the thinking block; set `LLM_DISABLE_THINKING=true` (or raise
`LLM_MAX_TOKENS`, if the context window allows it).

### Rate Limiting
```
Error: Rate limit exceeded
```

**Fix:** Add retry configuration:
```bash
export LLM_MAX_RETRIES=5
export LLM_TIMEOUT=120
```

### Timeout Errors
```
Error: Request timeout after 60 seconds
```

**Fix:** Increase timeout:
```bash
export LLM_TIMEOUT=120
```

### Model Not Found
```
Error: Model not found
```

**Fix:** Check available models for your provider:
- OpenAI: gpt-4o, gpt-4-turbo
- Anthropic: claude-3-opus, claude-3-sonnet
- Google: gemini-pro-vision

---

## Cost Estimates

| Provider | Cost per 1000 images | Notes |
|----------|---------------------|-------|
| OpenAI GPT-4o | ~$20-30 | Best accuracy |
| OpenAI GPT-4 Turbo | ~$10-20 | Good balance |
| Google Gemini | ~$5-10 | Most affordable |
| Self-hosted | Variable | Hardware dependent |

---

## Security Notes

⚠️ **Never commit API keys to git!**

- Keep `.env` in `.gitignore`
- Use environment variables in production
- Rotate keys regularly
- Monitor usage to prevent abuse

---

## Next Steps

1. Choose your provider and get an API key
2. Set environment variables
3. Restart the server
4. Test with real images
5. Monitor accuracy and costs

For questions or issues, check the logs:
```bash
RUST_LOG=debug cargo run --release -p ecoright-api
```
