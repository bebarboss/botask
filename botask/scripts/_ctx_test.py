import json
import urllib.error
import urllib.request

pad = ("Skill and tool documentation line. " * 40) + "\n"
system = "You are helpful. Reply briefly.\n" + (pad * 400)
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
                        "q": {"type": "string"},
                        "n": {"type": "integer"},
                    },
                    "required": ["q"],
                },
            },
        }
    )
body = {
    "model": "botask-qwen",
    "messages": [
        {"role": "system", "content": system},
        {"role": "user", "content": "Say hello in one short sentence."},
    ],
    "max_tokens": 48,
    "tools": tools,
    "think": False,
}
data = json.dumps(body).encode()
print("bytes", len(data))
req = urllib.request.Request(
    "http://127.0.0.1:11434/v1/chat/completions",
    data=data,
    headers={"Content-Type": "application/json"},
)
try:
    print(urllib.request.urlopen(req, timeout=600).read()[:900])
except urllib.error.HTTPError as e:
    print("HTTP", e.code, e.read()[:600])
except Exception as e:
    print("ERR", type(e).__name__, e)
