10 REM The mean and the standard deviation of a list, in Python (issue #215)
20 REM Start the interpreter with --allow-shell, in the folder of the project
25 ON ERROR PRINT "Cannot run the script: "; REPORT$ : END
30 J$ = "[]"
40 FOR I% = 0 TO 7
50   READ N%
60   J$ = JSONSET$(J$, "[" + STR$(I%) + "]", N%)
70 NEXT I%
80 PRINT "Numbers: "; J$
90 R$ = PYTHON$("examples/python/stats.py", J$)
100 PRINT "Mean: "; JSONGET(R$, "mean")
110 PRINT "Standard deviation: "; JSONGET(R$, "sd")
120 END
130 DATA 2, 4, 4, 4, 5, 5, 7, 9
