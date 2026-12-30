# A line for each case of a report of the suite: its number, what the suite says of it and what it says of its end.
import json
import sys

with open(sys.argv[1]) as report:
    for agent in json.load(report).values():
        for case, result in sorted(agent.items()):
            print("%s %s %s" % (case, result["behavior"], result["behaviorClose"]))
