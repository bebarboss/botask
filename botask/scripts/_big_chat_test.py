import json
import urllib.request

# Simulate a large system prompt (~200KB) with tools to stress the proxy path.
system = "You are a helpful assistant.\n" + ("Context line.\n" * 8000)
body = {
    "model": "qwen3:4b-instruct",
    "messages": [
        {"role": "system", "content": system},
        {"role": "user", "content": "Say hello in one short sentence."},
    ],
    "max_tokens": 40,
    "tools": [
        {
            "type": "function",
            "function": {
                "name": "noop",
                "description": "do nothing " + ("x" * 200),
                "parameters": {"type": "object", "properties": {}},
            },
        }
    ],
}
data = json.dumps(body).encode()
print("bytes", len(data))
req = urllib.request.Request(
    "http://172.18.0.1:11435/v1/chat/completions",
    data=data,
    headers={"Content-Type": "application/json"},
)
try:
    resp = urllib.request.urlopen(req, timeout=300)
    print(resp.read()[:800])
except Exception as e:
    print("ERR", type(e).__name__, e)
