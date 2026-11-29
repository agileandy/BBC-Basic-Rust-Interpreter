"""Read a JSON array of numbers from the standard input. Write a JSON object
with the mean and the population standard deviation of the numbers.

The example examples/python_stats.bas calls this script with PYTHON$
(issue #215). This script uses only the Python standard library.
"""

import json
import statistics
import sys

numbers = json.load(sys.stdin)
json.dump(
    {"mean": statistics.mean(numbers), "sd": statistics.pstdev(numbers)},
    sys.stdout,
)
print()
