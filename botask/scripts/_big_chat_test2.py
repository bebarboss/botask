import json
import urllib.error
import urllib.request

system = "You are a helpful assistant. Reply briefly.\n"
# Grow toward the OpenBot size (~850KB) in steps if needed.
pad = ("Skill description and tool docs. " * 50) + "\n"
system = system + (pad * 400)
tools = []
for i in range(80):
    tools.append(
        {
            "type": "function",
            "function": {
                "name": f"tool_{i}",
                "description": ("Useful tool for everyday tasks. " * 20),
                "parameters": {
                    "type": "object",
                    "properties": {
                        "q": {"type": "string", "description": "query text"},
                        "n": {"type": "integer", "description": "count"},
                    },
                    "required": ["q"],
                },
            },
        }
    )
body = {
    "model": "qwen3:4b-instruct",
    "messages": [
        {"role": "system", "content": system},
        {"role": "user", "content": "Say hello in one short sentence."},
    ],
    "max_tokens": 64,
    "tools": tools,
    "think": False,
}
data = json.dumps(body).encode()
print("bytes", len(data))
req = urllib.request.Request(
    "http://172.18.0.1:11435/v1/chat/completions",
    data=data,
    headers={"Content-Type": "application/json"},
)
try:
    resp = urllib.request.urlopen(req, timeout=600)
    print(resp.read()[:1000])
except urllib.error.HTTPError as e:
    print("HTTP", e.code, e.read()[:500])
except Exception as e:
    print("ERR", type(e).__name__, e)
