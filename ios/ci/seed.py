import json
import sys
import urllib.request

HOME = "http://localhost:8008/_matrix/client/v3"


def call(method, path, token=None, body=None):
    request = urllib.request.Request(HOME + path, method=method, data=json.dumps(body or {}).encode())
    request.add_header("Content-Type", "application/json")
    if token:
        request.add_header("Authorization", "Bearer " + token)
    with urllib.request.urlopen(request) as answer:
        return json.loads(answer.read() or b"{}")


def login(name):
    body = {"type": "m.login.password", "identifier": {"type": "m.id.user", "user": name}, "password": name}
    return call("POST", "/login", body=body)["access_token"]


alice = login("alice")
bob = login("bob")
counter = [0]


def send(token, room, content, kind="m.room.message"):
    counter[0] += 1
    return call("PUT", f"/rooms/{room}/send/{kind}/seed{counter[0]}", token, content)["event_id"]


def text(token, room, body):
    return send(token, room, {"msgtype": "m.text", "body": body})


space = call("POST", "/createRoom", alice, {"name": "Kova Club", "creation_content": {"type": "m.space"}, "preset": "public_chat"})["room_id"]
general = call("POST", "/createRoom", alice, {"name": "General", "topic": "Everything goes", "preset": "public_chat"})["room_id"]
call("PUT", f"/rooms/{space}/state/m.space.child/{general}", alice, {"via": ["localhost"]})
call("POST", f"/rooms/{general}/join", bob)
direct = call("POST", "/createRoom", bob, {"is_direct": True, "invite": ["@alice:localhost"], "preset": "trusted_private_chat"})["room_id"]
call("POST", f"/rooms/{direct}/join", alice)
call("PUT", "/user/@alice:localhost/account_data/m.direct", alice, {"@bob:localhost": [direct]})
call("PUT", "/user/@bob:localhost/account_data/m.direct", bob, {"@alice:localhost": [direct]})
text(bob, general, "Welcome to the club! Here is how things work.")
text(alice, general, "Thanks Bob. Looking forward to it.")
first = text(bob, general, "Meet at the cafe at 8:00")
send(bob, general, {"msgtype": "m.text", "body": "* Meet at the station at 8:30", "m.new_content": {"msgtype": "m.text", "body": "Meet at the station at 8:30"}, "m.relates_to": {"rel_type": "m.replace", "event_id": first}})
send(alice, general, {"msgtype": "m.text", "body": "**bold**, _italic_, `code` and a ||spoiler||", "format": "org.matrix.custom.html", "formatted_body": "<b>bold</b>, <i>italic</i>, <code>code</code> and a <span data-mx-spoiler>spoiler</span>"})
send(bob, general, {"m.relates_to": {"rel_type": "m.annotation", "event_id": first, "key": "\U0001F44D"}}, "m.reaction")
send(alice, general, {"msgtype": "m.text", "body": "> quoted\n\n- one\n- two", "format": "org.matrix.custom.html", "formatted_body": "<blockquote>quoted</blockquote><ul><li>one</li><li>two</li></ul>"})
send(bob, general, {"org.matrix.msc3381.poll.start": {"question": {"org.matrix.msc1767.text": "Pizza or pasta?"}, "kind": "org.matrix.msc3381.poll.disclosed", "max_selections": 1, "answers": [{"id": "a", "org.matrix.msc1767.text": "Pizza"}, {"id": "b", "org.matrix.msc1767.text": "Pasta"}]}, "org.matrix.msc1767.text": "Pizza or pasta?"}, "org.matrix.msc3381.poll.start")
text(bob, direct, "Hey Alice, are you there?")
text(alice, direct, "Yes! Testing Kova on iOS.")
print(json.dumps({"general": general, "direct": direct, "space": space}))
sys.stdout.flush()
