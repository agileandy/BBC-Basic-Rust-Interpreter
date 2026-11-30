10 REM NEURALNET: a neural network with the shape that you choose
20 REM
30 REM Type  CHAIN "examples/neuralnet.bas"  (or the full path of the file)
40 REM The program writes a temporary file to the current folder.
50 REM Choose a task, then give the network as a line of layers: the number
60 REM of inputs, then nodes:activation for each hidden layer and for the
70 REM output layer. For example:  4 16:tanh 8:relu 1:sigmoid
80 REM The activations are sigmoid, tanh, relu, linear and softmax. Softmax
90 REM is only for the output layer. Press Return to keep a default value.
100 REM
110 REM The speed: each step of the network is a whole-array statement (the
120 REM matrix product "." and MATSIGMOID, MATTANH, MATRELU, MATSOFTMAX).
130 REM The interpreter runs these statements in Rust, about 100 times faster
140 REM than a FOR loop. They take only named arrays, so the program writes
150 REM the code of the layers for your shape to a temporary library, and
160 REM INSTALLs it. The training uses all the examples in each step, with
170 REM the Adam method.
180 REM
190 gen% = 0 : ON ERROR PROCfail : END
210 PROCsetup
220 PROCchoose
230 PROCmake_data
240 PROCbuild
250 PROCnn_dim
260 PROCnn_init
270 PROCtrain
280 PROCshow
290 END
300 REM
310 REM The tasks: the name, the default network, the rate and the epochs
320 DATA parity, "6 24:tanh 1:sigmoid", "0.05", 400
330 DATA spiral, "2 16:relu 16:relu 3:softmax", "0.03", 600
340 DATA sine, "1 16:tanh 16:tanh 1:linear", "0.02", 800
350 REM The activations, in the order of their codes 1 to 5
360 DATA sigmoid, tanh, relu, linear, softmax
370 REM
1000 REM ===== The settings =====
1010 DEF PROCsetup
1020 LOCAL i%
1030 REM MAXL% is the largest number of layers after the inputs
1040 MAXL% = 20 : seed = 2024
1050 DIM task$(3), dspec$(3), drate$(3), depochs%(3), actname$(5)
1060 DIM n%(MAXL%), act%(MAXL%), word$(MAXL%)
1070 FOR i% = 1 TO 3 : READ task$(i%), dspec$(i%), drate$(i%), depochs%(i%) : NEXT
1080 FOR i% = 1 TO 5 : READ actname$(i%) : NEXT
1090 ENDPROC
1100 REM
1110 DEF PROCchoose
1120 LOCAL e$
1130 PRINT "NEURALNET: a neural network with the shape that you choose"
1140 PRINT
1150 PRINT "Tasks:  1 parity  (1 to 12 inputs, 1 output)"
1160 PRINT "        2 spiral  (2 inputs, 1 to 8 outputs: a class for each)"
1170 PRINT "        3 sine    (1 input, 1 output)"
1180 REPEAT
1190   task% = VAL FNask$("Task", "1")
1200 UNTIL task% >= 1 AND task% <= 3
1210 classify% = (task% <> 3)
1220 PRINT "A network is the inputs, then nodes:activation for each layer."
1230 PRINT "The activations: sigmoid tanh relu linear softmax"
1240 REPEAT
1250   e$ = FNparse$(FNask$("Network", dspec$(task%)))
1260   IF e$ <> "" THEN PRINT e$
1270 UNTIL e$ = ""
1280 REPEAT
1290   rate$ = FNask$("Learning rate", drate$(task%)) : rate = VAL rate$
1300 UNTIL rate > 0
1310 REPEAT
1320   epochs% = VAL FNask$("Epochs", STR$(depochs%(task%)))
1330 UNTIL epochs% > 0
1340 ENDPROC
1350 REM
1360 REM Ask a question. An empty answer gives the default d$.
1370 DEF FNask$(q$, d$)
1380 LOCAL a$
1390 PRINT q$;" [";d$;"]: ";
1400 INPUT LINE "" a$
1410 IF a$ = "" THEN a$ = d$
1420 = a$
1430 REM
2000 REM ===== Read the network line =====
2010 REM Fill n%() and act%(), and set L% to the number of layers after the
2020 REM inputs. Give an empty string, or the first fault in the line.
2030 DEF FNparse$(s$)
2040 LOCAL i%, k%, l%, c%, w$, a$, e$
2050 k% = -1 : s$ += " "
2060 REPEAT
2070   i% = INSTR(s$, " ")
2080   w$ = LEFT$(s$, i% - 1) : s$ = MID$(s$, i% + 1)
2090   IF w$ <> "" THEN k% += 1 : IF k% <= MAXL% THEN word$(k%) = w$
2100 UNTIL s$ = ""
2110 IF k% < 1 THEN = "Give the inputs and 1 or more layers, for example 4 16:tanh 1:sigmoid"
2120 IF k% > MAXL% THEN = "Too many layers: the limit is " + STR$(MAXL%)
2130 l% = -1
2140 REPEAT
2150   l% += 1
2160   w$ = word$(l%) : a$ = "" : c% = INSTR(w$, ":")
2170   IF c% THEN a$ = MID$(w$, c% + 1) : w$ = LEFT$(w$, c% - 1)
2180   n%(l%) = VAL w$
2190   IF STR$(n%(l%)) <> w$ OR n%(l%) < 1 OR n%(l%) > 1024 THEN e$ = "Bad node count (1 to 1024): " + word$(l%)
2200   IF e$ = "" AND l% = 0 AND a$ <> "" THEN e$ = "The inputs have no activation: " + word$(l%)
2210   IF e$ = "" AND l% > 0 THEN e$ = FNcheck_act$(l%, a$, l% = k%)
2220 UNTIL l% = k% OR e$ <> ""
2230 IF e$ <> "" THEN = e$
2240 CASE task% OF
2250   WHEN 1
2260     IF n%(0) > 12 OR n%(k%) <> 1 THEN e$ = "The parity task has 1 to 12 inputs and 1 output"
2270   WHEN 2
2280     IF n%(0) <> 2 OR n%(k%) > 8 THEN e$ = "The spiral task has 2 inputs and 1 to 8 outputs"
2290   WHEN 3
2300     IF n%(0) <> 1 OR n%(k%) <> 1 THEN e$ = "The sine task has 1 input and 1 output"
2310 ENDCASE
2320 IF e$ <> "" THEN = e$
2330 L% = k% : shape$ = STR$(n%(0))
2340 FOR l% = 1 TO L% : shape$ += " -> " + STR$(n%(l%)) + " " + actname$(act%(l%)) : NEXT
2350 = ""
2360 REM
2370 REM Set act%(l%) from the name a$. Give the fault, or an empty string.
2380 DEF FNcheck_act$(l%, a$, out%)
2390 LOCAL i%
2400 IF a$ = "" THEN = "Give an activation for layer " + STR$(l%) + ", for example " + STR$(n%(l%)) + ":tanh"
2410 act%(l%) = 0
2420 FOR i% = 1 TO 5 : IF actname$(i%) = a$ THEN act%(l%) = i%
2430 NEXT
2440 IF act%(l%) = 0 THEN = "Unknown activation: " + a$
2450 IF act%(l%) = 5 AND NOT out% THEN = "Softmax is only for the output layer"
2460 IF act%(l%) = 5 AND n%(l%) < 2 THEN = "Softmax needs 2 or more outputs"
2470 = ""
2480 REM
3000 REM ===== The examples: x() has the inputs and y() the targets =====
3010 DEF PROCmake_data
3020 LOCAL i%, j%, b%, c%, m%, classes%, r, t
3030 I% = n%(0) : O% = n%(L%)
3040 classes% = O% : IF classes% = 1 THEN classes% = 2
3050 CASE task% OF
3060   WHEN 1 : N% = 2 ^ I%
3070   WHEN 2 : N% = classes% * 100
3080   WHEN 3 : N% = 100
3090 ENDCASE
3100 REM one() and onet() are columns and rows of 1s, for the biases
3110 DIM x(N% - 1, I% - 1), xt(I% - 1, N% - 1), y(N% - 1, O% - 1), p(N% - 1, O% - 1)
3120 DIM one(N% - 1, 0), onet(0, N% - 1)
3130 one() = 1 : onet() = 1 : k = 1 / N%
3140 CASE task% OF
3150   WHEN 1
3160     REM Each pattern of I% bits, as -1 and 1. The target is 1 for an odd count.
3170     FOR i% = 0 TO N% - 1
3180       c% = 0 : m% = i%
3190       FOR b% = 0 TO I% - 1
3200         x(i%, b%) = (m% MOD 2) * 2 - 1 : c% += m% MOD 2 : m% = m% DIV 2
3210       NEXT
3220       y(i%, 0) = c% MOD 2
3230     NEXT
3240   WHEN 2
3250     REM An arm of 100 points for each class, from the centre out
3260     FOR c% = 0 TO classes% - 1
3270       FOR j% = 0 TO 99
3280         i% = c% * 100 + j% : r = j% / 99
3290         t = c% * 2 * PI / classes% + r * 4 + (FNrand - 0.5) * 0.4
3300         x(i%, 0) = r * SIN t : x(i%, 1) = r * COS t
3310         IF O% = 1 THEN y(i%, 0) = c% ELSE y(i%, c%) = 1
3320       NEXT
3330     NEXT
3340   WHEN 3
3350     FOR i% = 0 TO N% - 1
3360       x(i%, 0) = i% / (N% - 1) * 2 - 1 : y(i%, 0) = SIN(x(i%, 0) * PI)
3370     NEXT
3380 ENDCASE
3390 MATTRANSPOSE xt(), x()
3400 ENDPROC
3410 REM
3420 REM A random number from 0 to 1 (Park and Miller). The same seed gives
3430 REM the same examples and the same start weights in each run.
3440 DEF FNrand
3450 seed *= 16807
3460 seed -= INT(seed / 2147483647) * 2147483647
3470 = seed / 2147483647
3480 REM
4000 REM ===== Write the code of the layers, and INSTALL it =====
4010 REM The arrays of layer l: w (weights) and b (biases), with g (gradient),
4020 REM m and v (Adam averages) and u (the change) for each. a (outputs,
4030 REM x() for layer 0 and p() for the last layer), d (error), f (slope
4040 REM of the activation), t (a transposed) and wt (w transposed).
4050 DEF PROCbuild
4060 LOCAL l%
4070 lib$ = "nnlayers" + STR$(TIME) + ".tmp"
4080 gen% = OPENOUT lib$
4090 PROCemit("REM The layers of " + shape$ + ", from neuralnet.bas")
4100 PROCemit("REM A whole-array expression runs from left to right:")
4110 PROCemit("REM p() - y() * k is (p - y) * k.")
4120 PROCemit("DEF PROCnn_dim")
4130 FOR l% = 1 TO L% : PROCgen_dim(l%) : NEXT
4140 PROCemit("ENDPROC")
4150 PROCemit("DEF PROCnn_init")
4160 PROCemit("LOCAL r%, c%")
4170 FOR l% = 1 TO L% : PROCgen_init(l%) : NEXT
4180 PROCemit("ENDPROC")
4190 PROCemit("DEF PROCnn_forward")
4200 FOR l% = 1 TO L% : PROCgen_forward(l%) : NEXT
4210 PROCemit("ENDPROC")
4220 PROCemit("DEF PROCnn_backward")
4230 PROCgen_backward
4240 PROCemit("ENDPROC")
4250 PROCemit("DEF PROCnn_update(s)")
4260 FOR l% = 1 TO L% : PROCgen_adam("w" + STR$(l%)) : PROCgen_adam("b" + STR$(l%)) : NEXT
4270 PROCemit("ENDPROC")
4280 CLOSE #gen% : gen% = 0
4290 INSTALL lib$
4300 OSCLI "DELETE " + lib$
4310 ENDPROC
4320 REM
4330 DEF PROCemit(t$)
4340 PRINT #gen%, t$
4350 ENDPROC
4360 REM
4370 REM The name of the outputs of layer l%
4380 DEF FNa$(l%)
4390 IF l% = 0 THEN = "x"
4400 IF l% = L% THEN = "p"
4410 = "a" + STR$(l%)
4420 REM
4430 REM The size text "(r,c)" of an array
4440 DEF FNsize$(r%, c%) = "(" + STR$(r% - 1) + "," + STR$(c% - 1) + ")"
4450 REM
4460 REM TRUE if layer l% needs the slope of its activation: each hidden
4470 REM layer that is not linear, and an output layer of tanh or relu. The
4480 REM loss of sigmoid, softmax and linear outputs makes the error p - y.
4490 DEF FNslope(l%)
4500 IF l% < L% THEN = act%(l%) <> 4
4510 = act%(l%) = 2 OR act%(l%) = 3
4520 REM
4530 DEF PROCgen_dim(l%)
4540 LOCAL l$, w$, b$, r$
4550 l$ = STR$(l%)
4560 w$ = FNsize$(n%(l% - 1), n%(l%)) : b$ = FNsize$(1, n%(l%)) : r$ = FNsize$(N%, n%(l%))
4570 PROCemit("DIM w" + l$ + w$ + ", gw" + l$ + w$ + ", mw" + l$ + w$ + ", vw" + l$ + w$ + ", uw" + l$ + w$)
4580 PROCemit("DIM b" + l$ + b$ + ", gb" + l$ + b$ + ", mb" + l$ + b$ + ", vb" + l$ + b$ + ", ub" + l$ + b$)
4590 PROCemit("DIM d" + l$ + r$)
4600 IF l% < L% THEN PROCemit("DIM a" + l$ + r$)
4610 IF FNslope(l%) THEN PROCemit("DIM f" + l$ + r$)
4620 IF l% > 1 THEN PROCemit("DIM t" + l$ + FNsize$(n%(l% - 1), N%) + ", wt" + l$ + FNsize$(n%(l%), n%(l% - 1)))
4630 ENDPROC
4640 REM
4650 REM Random start weights from -s to s. Relu layers use s = SQR(6 / in)
4660 REM (He), the others s = SQR(6 / (in + out)) (Glorot). The biases are 0.
4670 DEF PROCgen_init(l%)
4680 LOCAL s
4690 s = SQR(6 / (n%(l% - 1) + n%(l%)))
4700 IF act%(l%) = 3 THEN s = SQR(6 / n%(l% - 1))
4710 PROCemit("FOR r% = 0 TO " + STR$(n%(l% - 1) - 1) + " : FOR c% = 0 TO " + STR$(n%(l%) - 1) + " : w" + STR$(l%) + "(r%, c%) = (FNrand * 2 - 1) * " + STR$(s) + " : NEXT : NEXT")
4720 ENDPROC
4730 REM
4740 REM a = (outputs of the last layer) . w + one . b, then the activation
4750 DEF PROCgen_forward(l%)
4760 LOCAL a$, l$
4770 a$ = FNa$(l%) : l$ = STR$(l%)
4780 PROCemit(a$ + "() = " + FNa$(l% - 1) + "() . w" + l$ + "() : " + a$ + "() += one() . b" + l$ + "()")
4790 CASE act%(l%) OF
4800   WHEN 1 : PROCemit("MATSIGMOID " + a$ + "(), " + a$ + "()")
4810   WHEN 2 : PROCemit("MATTANH " + a$ + "(), " + a$ + "()")
4820   WHEN 3 : PROCemit("MATRELU " + a$ + "(), " + a$ + "()")
4830   WHEN 5 : PROCemit("MATSOFTMAX " + a$ + "(), " + a$ + "()")
4840 ENDCASE
4850 ENDPROC
4860 REM
4870 REM From the last layer back to the first: the gradients gw and gb, and
4880 REM the error d of the layer before
4890 DEF PROCgen_backward
4900 LOCAL l%, l$, m$, t$
4910 l$ = STR$(L%)
4920 PROCemit("d" + l$ + "() = p() - y() * k")
4930 IF FNslope(L%) THEN PROCgen_slope(L%)
4940 FOR l% = L% TO 1 STEP -1
4950   l$ = STR$(l%) : m$ = STR$(l% - 1) : t$ = "xt"
4960   IF l% > 1 THEN t$ = "t" + l$ : PROCemit("MATTRANSPOSE " + t$ + "(), " + FNa$(l% - 1) + "()")
4970   PROCemit("gw" + l$ + "() = " + t$ + "() . d" + l$ + "() : gb" + l$ + "() = onet() . d" + l$ + "()")
4980   IF l% > 1 THEN PROCemit("MATTRANSPOSE wt" + l$ + "(), w" + l$ + "() : d" + m$ + "() = d" + l$ + "() . wt" + l$ + "()")
4990   IF l% > 1 THEN IF FNslope(l% - 1) THEN PROCgen_slope(l% - 1)
5000 NEXT
5010 ENDPROC
5020 REM
5030 REM f = the slope of the activation at the outputs a, then d = d * f
5040 DEF PROCgen_slope(l%)
5050 LOCAL a$, f$
5060 a$ = FNa$(l%) + "()" : f$ = "f" + STR$(l%) + "()"
5070 CASE act%(l%) OF
5080   WHEN 1 : PROCemit(f$ + " = 1 - " + a$ + " * " + a$)
5090   WHEN 2 : PROCemit(f$ + " = 0 - " + a$ + " * " + a$ + " + 1")
5100   WHEN 3 : PROCemit(f$ + " = " + a$ + " * 1E30 : MATTANH " + f$ + ", " + f$)
5110 ENDCASE
5120 PROCemit("d" + STR$(l%) + "() *= " + f$)
5130 ENDPROC
5140 REM
5150 REM Adam: m = 0.9 m + 0.1 g, v = 0.999 v + 0.001 g g, x -= s m / SQR v
5160 DEF PROCgen_adam(x$)
5170 PROCemit("m" + x$ + "() *= 0.9 : m" + x$ + "() += g" + x$ + "() * 0.1")
5180 PROCemit("v" + x$ + "() *= 0.999 : v" + x$ + "() += g" + x$ + "() * g" + x$ + "() * 0.001")
5190 PROCemit("u" + x$ + "() = v" + x$ + "() ^ 0.5 + 1E-8 : u" + x$ + "() = m" + x$ + "() / u" + x$ + "() : " + x$ + "() -= u" + x$ + "() * s")
5200 ENDPROC
5210 REM
6000 REM ===== Training =====
6010 DEF PROCtrain
6020 LOCAL e%, every%, t0%
6030 every% = epochs% DIV 10 : IF every% < 1 THEN every% = 1
6040 PRINT
6050 PRINT "Network: ";shape$;"  (";FNcount;" weights and biases)"
6060 PRINT "Training on ";N%;" examples, ";epochs%;" epochs, Adam rate ";rate$
6070 IF classify% THEN PRINT "  epoch      loss  accuracy" ELSE PRINT "  epoch      loss"
6080 t0% = TIME
6090 FOR e% = 1 TO epochs%
6100   PROCnn_forward
6110   PROCnn_backward
6120   PROCnn_update(rate * SQR(1 - 0.999 ^ e%) / (1 - 0.9 ^ e%))
6130   IF e% MOD every% = 0 THEN PROCreport(e%)
6140 NEXT
6150 time% = TIME - t0% : IF time% < 1 THEN time% = 1
6160 PROCnn_forward
6170 ENDPROC
6180 REM
6190 DEF PROCreport(e%)
6200 PRINT FNpad$(STR$(e%), 7);FNpad$(FNfix$(FNloss, 5), 10);
6210 IF classify% THEN PRINT FNpad$(FNfix$(FNaccuracy * 100, 1), 9);"%" ELSE PRINT
6220 ENDPROC
6230 REM
6240 DEF FNcount
6250 LOCAL l%, c%
6260 FOR l% = 1 TO L% : c% += (n%(l% - 1) + 1) * n%(l%) : NEXT
6270 = c%
6280 REM
6290 REM The loss of the last forward pass: cross-entropy for sigmoid and
6300 REM softmax outputs, else the mean squared error
6310 DEF FNloss
6320 LOCAL i%, j%, q, s
6330 FOR i% = 0 TO N% - 1
6340   FOR j% = 0 TO O% - 1
6350     q = p(i%, j%)
6360     CASE act%(L%) OF
6370       WHEN 1
6380         q = FNclip(q) : IF y(i%, j%) > 0.5 THEN s -= LN q ELSE s -= LN(1 - q)
6390       WHEN 5
6400         IF y(i%, j%) > 0.5 THEN s -= LN FNclip(q)
6410       OTHERWISE
6420         s += (q - y(i%, j%)) ^ 2 / O%
6430     ENDCASE
6440   NEXT
6450 NEXT
6460 = s / N%
6470 REM
6480 DEF FNclip(q)
6490 IF q < 1E-12 THEN = 1E-12
6500 IF q > 1 - 1E-12 THEN = 1 - 1E-12
6510 = q
6520 REM
6530 REM The part of the examples in the correct class: p >= 0.5 for 1
6540 REM output, else the output with the largest value
6550 DEF FNaccuracy
6560 LOCAL i%, j%, k%, bp%, by%
6570 FOR i% = 0 TO N% - 1
6580   IF O% = 1 THEN
6590     IF (p(i%, 0) >= 0.5) = (y(i%, 0) >= 0.5) THEN k% += 1
6600   ELSE
6610     bp% = 0 : by% = 0
6620     FOR j% = 1 TO O% - 1
6630       IF p(i%, j%) > p(i%, bp%) THEN bp% = j%
6640       IF y(i%, j%) > y(i%, by%) THEN by% = j%
6650     NEXT
6660     IF bp% = by% THEN k% += 1
6670   ENDIF
6680 NEXT
6690 = k% / N%
6700 REM
7000 REM ===== The result =====
7010 DEF PROCshow
7020 LOCAL r%, rows%, i%, j%, row$
7030 PRINT
7040 IF classify% THEN PRINT "Result: accuracy ";FNfix$(FNaccuracy * 100, 1);"%  loss ";FNfix$(FNloss, 5) ELSE PRINT "Result: loss ";FNfix$(FNloss, 5)
7050 PRINT "Time: ";FNfix$(time% / 100, 2);" s, ";INT(epochs% * 100 / time%);" epochs a second"
7060 PRINT
7070 PRINT "Examples: inputs -> outputs (targets)"
7080 rows% = 6 : IF N% < rows% THEN rows% = N%
7090 FOR r% = 0 TO rows% - 1
7100   i% = (r% * 2 + 1) * N% DIV (rows% * 2) : row$ = ""
7110   FOR j% = 0 TO I% - 1 : row$ += FNpad$(FNfix$(x(i%, j%), 2), 6) : NEXT
7120   row$ += "  ->"
7130   FOR j% = 0 TO O% - 1 : row$ += " " + FNfix$(p(i%, j%), 3) : NEXT
7140   row$ += "  ("
7150   FOR j% = 0 TO O% - 1 : row$ += FNfix$(y(i%, j%), 2) + " " : NEXT
7160   PRINT LEFT$(row$, LEN row$ - 1);")"
7170 NEXT
7180 ENDPROC
7190 REM
7200 REM x with d% decimal places, as text: FNfix$(0.5, 3) is "0.500"
7210 DEF FNfix$(x, d%)
7220 LOCAL n, s$
7230 n = INT(ABS x * 10 ^ d% + 0.5) : s$ = STR$(n)
7240 IF LEN s$ <= d% THEN s$ = STRING$(d% + 1 - LEN s$, "0") + s$
7250 s$ = LEFT$(s$, LEN s$ - d%) + "." + RIGHT$(s$, d%)
7260 IF x < 0 AND n > 0 THEN s$ = "-" + s$
7270 = s$
7280 REM
7290 REM s$ with spaces before it, to a length of n%
7300 DEF FNpad$(s$, n%)
7310 IF LEN s$ >= n% THEN = s$
7320 = STRING$(n% - LEN s$, " ") + s$
7330 REM
8000 REM ===== Errors =====
8010 REM ON ERROR OFF first, so that an error here cannot start this again
8015 DEF PROCfail
8020 ON ERROR OFF : IF gen% THEN CLOSE #gen% : gen% = 0
8030 PRINT
8040 IF ERR = 17 THEN PRINT "Stopped" ELSE PRINT "Error ";ERR;": ";REPORT$;" at line ";ERL
8050 ENDPROC
