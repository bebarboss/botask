import urllib.request

body = open(
    "/mnt/c/Users/blueb/Documents/botask/botask/scripts/_chat_test.json", "rb"
).read()
req = urllib.request.Request(
    "http://172.18.0.1:11435/v1/chat/completions",
    data=body,
    headers={"Content-Type": "application/json"},
)
print(urllib.request.urlopen(req, timeout=180).read()[:1200])
