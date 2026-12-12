# mock-provider

A loopback-only recording stand-in for the Anthropic Messages API and the OpenAI Chat Completions API. It lets characterization and offline checks exercise print and streaming paths with a dummy key and no network access. It is a test tool, never a Provider offered to users.

```sh
cargo build --release --manifest-path tools/mock-provider/Cargo.toml
tools/mock-provider/target/release/mock-provider --log requests.jsonl --reply "Mock reply."
```

The first stdout line is `listening http://127.0.0.1:<port>`. Point the client's base URL at it (for the comparator: `ANTHROPIC_BASE_URL`; for an OpenAI client, whose base URL includes `/v1`: `OPENAI_BASE_URL=http://127.0.0.1:<port>/v1`) and supply a dummy key. Binding a non-loopback address is refused.

| Option | Effect |
| --- | --- |
| `--addr 127.0.0.1:0` | Loopback address to bind; port 0 picks a free port. |
| `--log FILE` | Append the JSON Lines log here (default: stderr). |
| `--reply TEXT` | Text of the canned reply (default `Mock reply.`). |
| `--tick-ms N` | Wait N ms before each streamed event. |
| `--manual-ticks` | Hold each streamed event until `POST /__mock/tick?n=K` releases K events. Releases accumulate across streams. |
| `--events FILE` | Replace the default stream with raw SSE events separated by blank lines. `{{model}}` becomes the requested model. |
| `--queue-events FILE` | Repeatable. Each file, in order, answers one targeted streamed request (same format as `--events`), for example a `tool_use` turn followed by the default text reply. Once the queue is empty, `--events` or the default stream applies. |
| `--target-model MODEL` | Only Messages and Chat Completions requests for this model are held by `--manual-ticks`, take `--queue-events` scripts and use `--respond` plans; others get the default reply at once. Without it, every such request is targeted. |
| `--respond PLAN` | Repeatable. The Nth targeted request, on either route, uses the Nth plan; later ones get `reply`. Plans: `reply` (the `--reply` text), `reply:TEXT` (this text instead), `status:CODE[;NAME=VALUE]...` (an API-style error body with that status, before any streaming; each `NAME=VALUE` adds a response header, for example `status:429;retry-after=2` or `status:500;x-should-retry=false`), `drop:N` (stream, then close the connection in place of event N, counting from 0; a non-streaming request is closed unanswered), `close` (read the request, then close the connection before the status line, sending no byte; an orderly close with FIN), `reset` (as `close`, but the socket is closed with `SO_LINGER` on and a zero timeout, so the client sees a TCP reset (RST) instead of a FIN) and `reset:N` (as `drop:N`, but the connection ends with that reset in place of event N; `reset:0` resets right after the status line and headers). |
| `--no-request-id` | Send no `request-id` header (on the Chat Completions route, no `x-request-id`) on any response, as some compatible servers do. |
| `--header NAME=VALUE` | Repeatable. Every response outside the control routes carries this header right after the request ID header, in the given order; the value may be empty. With `--no-request-id`, `--header request-id=` sends an empty `request-id` and `--header x-amzn-requestid=ID` sends only that ID. |

Routes:

- `POST /v1/messages` (any query string): an SSE stream when the body has `"stream": true`, otherwise one JSON message. The default stream is `message_start`, `content_block_start`, one `text_delta` per word, `content_block_stop`, `message_delta` (`end_turn`) and `message_stop`. Usage is 12 input and 5 output tokens; IDs are `msg_mock_NNNNNN` and `req_mock_NNNNNN` by request sequence.
- `POST /v1/chat/completions` (any query string): an SSE stream of `data:` lines when the body has `"stream": true`, otherwise one `chat.completion` object with the reply as its one choice's message. The default stream is a `chat.completion.chunk` whose delta has the `assistant` role and empty content, one chunk whose delta holds the next word of the reply as `content`, a chunk with an empty delta and `finish_reason` `stop`, then, only when the body has `"include_usage": true` (`stream_options`), a chunk with no choices and `usage` (12 prompt, 5 completion and 17 total tokens), and last `data: [DONE]`. Each of these is one event for `--manual-ticks`, `--tick-ms`, `drop:N` and `reset:N`. Chunk IDs are `chatcmpl-mock-NNNNNN` by request sequence, `created` is 0 and `model` is the requested model. The response's request ID header is `x-request-id`, `req_mock_NNNNNN`. `--events` and `--queue-events` scripts replace this stream as they do the Messages stream.
- `POST /v1/messages/count_tokens`: `{"input_tokens":12}`.
- Any other path: 404 with an API-style error body.
- `POST /__mock/tick?n=K` and `POST /__mock/shutdown` are control routes. A tick is logged as `{"type":"tick","n","tMs"}`; shutdown is not logged.

Error bodies have the API shape `{"type":"error","error":{"type","message"}}`: 401 `authentication_error` / `invalid x-api-key`, 429 `rate_limit_error`, 529 `overloaded_error` / `Overloaded`, other 5xx `api_error` / `Internal server error`. On the Chat Completions route they have that API's shape `{"error":{"message","type","param":null,"code"}}`: 400 `invalid_request_error` / `mock-provider: invalid request` with code null, 401 `invalid_request_error` / `Incorrect API key provided` with code `invalid_api_key`, 404 code `model_not_found`, 429 type `requests` with code `rate_limit_exceeded`, other 5xx `server_error` / `The server had an error while processing your request` with code null. A status plan sends `content-type`, the request ID header (unless `--no-request-id`), the `--header` lines, the headers it names (after the request ID header, in the given order), `content-length` and `connection`; without named headers no `retry-after`, `retry-after-ms` or `x-should-retry` header is sent. Header names are tokens of letters, digits and `-`; a value may hold any text except `;` and line breaks.

Each request is logged before it is answered as `{"type":"request","seq","tMs","method","target","path","headers","bodyUtf8"}`, with headers in arrival order. Header names keep the case the client sent; the mock itself matches names without regard to case. Each streamed event is logged after it is written, as `{"type":"event","seq","index","tMs"}`. A held stream checks for a closed connection while it waits; if the client has gone, `{"type":"closed","seq","tMs","eventsWritten"}` is logged. A `drop:N`, `close`, `reset` or `reset:N` plan logs `{"type":"dropped","seq","tMs","eventsWritten"}` when it closes the connection; for `close` and `reset`, `eventsWritten` is 0 and the response record has status 0. The log does not tell `close` from `reset`, or `drop:N` from `reset:N`; the plan does. With `--manual-ticks` or `--tick-ms`, a cut waits for its own release like an event, so the client has read the earlier events before the reset arrives; without either, a reset can discard events the client has not read yet. A `{"type":"response","seq","tMs","status","eventsWritten","completed"}` record follows; `completed: false` means the response did not finish (the client went away, or the plan dropped it).

The log holds whatever the client sent, including system prompts and keys. Keep it with raw captures outside the repository.
