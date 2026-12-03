"""Tool-free practice draft with fictional questions, returned in reverse kind order."""
import json
import os
import sys

HERE = os.path.dirname(os.path.realpath(__file__))
ARGS = sys.argv[3:]
if ARGS[:1] == ["--version"]:
    print("2.1.292 (Claude Code)")
elif ARGS[:1] == ["auth"]:
    print(json.dumps({"loggedIn": True, "authMethod": "api_key"}))
else:
    n = len([name for name in os.listdir(HERE) if name.startswith("stdin")])
    with open(os.path.join(HERE, "stdin%d" % n), "w") as stream:
        stream.write(sys.stdin.read())
    questions = [{"n": i, "header": kind, "question": "Which classroom task comes first?",
                  "recommended": "A", "options": [{"label": "Read quietly"},
                                                       {"label": "Work together"}]}
                 for i, kind in enumerate(["sequencing", "scope"], 1)]
    if os.path.exists(os.path.join(HERE, "bad")):
        questions[0]["header"] = "unknown-kind"
    print(json.dumps({"type": "result", "subtype": "success", "is_error": False,
                      "result": "", "total_cost_usd": 0.02,
                      "usage": {"input_tokens": 900, "output_tokens": 200},
                      "structured_output": {"questions": questions}}))
