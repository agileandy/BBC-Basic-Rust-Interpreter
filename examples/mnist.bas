10 REM MNIST: a neural network learns to read handwritten digits
20 REM
30 REM Get the 4 MNIST files one time (about 11 MB), in a terminal:
40 REM   mkdir mnist ; cd mnist
50 REM   for f in train-images-idx3-ubyte train-labels-idx1-ubyte \
60 REM     t10k-images-idx3-ubyte t10k-labels-idx1-ubyte ; do
70 REM     curl -O https://ossci-datasets.s3.amazonaws.com/mnist/$f.gz
80 REM     gunzip $f.gz ; done
90 REM Then start the interpreter in the folder that holds "mnist", and
100 REM type  CHAIN "examples/mnist.bas"  (or the full path of the file).
110 REM
120 REM Each image has 28 x 28 pixels, so the network has 784 inputs, and
130 REM 10 outputs: one for each digit. You choose the hidden layers and
140 REM their activations, for example  784 128:relu 64:relu 10:softmax
150 REM Press Return to keep a default value.
160 REM
170 REM The speed: each step of the network is a whole-array statement,
180 REM which the interpreter runs in Rust. These statements take only named
190 REM arrays, so the program writes code for your network and your data
200 REM sizes to a temporary library, and INSTALLs it. The code keeps each
210 REM batch of images in its own array (bx1, bx2 ...), so that one
220 REM statement copies a batch. The batches stay the same, and their order
230 REM changes in each epoch. The memory: about 7 MB for 1000 images.
240 REM
250 gen% = 0 : fi% = 0 : fl% = 0 : ON ERROR PROCfail : END
260 PROCsetup
270 PROCchoose
280 PROCbuild
290 PROCnn_dim
300 PROCread_set(0, "train", NT%)
310 PROCread_set(KT%, "t10k", NV%)
320 PROCnn_init
330 PROCtrain
340 PROCshow
350 END
360 REM
370 REM The activations, in the order of their codes 1 to 5
380 DATA sigmoid, tanh, relu, linear, softmax
390 REM
1000 REM ===== The settings =====
1010 DEF PROCsetup
1020 LOCAL i%
1030 REM MAXL% is the largest number of layers after the inputs
1040 MAXL% = 20 : seed = 2024
1050 DIM n%(MAXL%), act%(MAXL%), word$(MAXL%), actname$(5)
1060 FOR i% = 1 TO 5 : READ actname$(i%) : NEXT
1070 ENDPROC
1080 REM
1090 DEF PROCchoose
1100 LOCAL e$, n%
1110 PRINT "MNIST: a neural network learns to read handwritten digits"
1120 PRINT
1130 dir$ = FNask$("Data folder", "mnist")
1140 counttrain% = FNcheck_set(dir$ + "/train")
1150 counttest% = FNcheck_set(dir$ + "/t10k")
1160 PRINT "The folder has ";counttrain%;" training images and ";counttest%;" test images."
1170 NT% = FNask_number("Training images", FNmin(10000, counttrain%), 1, counttrain%)
1180 NV% = FNask_number("Test images", FNmin(2000, counttest%), 1, counttest%)
1190 PRINT "A network is 784 inputs, then nodes:activation for each layer, and"
1200 PRINT "10 outputs. The activations: sigmoid tanh relu linear softmax"
1210 REPEAT
1220   e$ = FNparse$(FNask$("Network", "784 128:relu 10:softmax"))
1230   IF e$ <> "" THEN PRINT e$
1240 UNTIL e$ = ""
1250 REPEAT
1260   rate$ = FNask$("Learning rate", "0.003") : rate = VAL rate$
1270 UNTIL rate > 0
1280 n% = FNmin(NT%, NV%)
1290 B% = FNask_number("Batch size", FNmin(100, n%), 1, FNmin(1000, n%))
1300 epochs% = FNask_number("Epochs", 5, 1, 1000)
1310 REM Use whole batches only
1320 KT% = NT% DIV B% : KV% = NV% DIV B% : NT% = KT% * B% : NV% = KV% * B%
1330 DIM order%(KT%), label%(NV% - 1), guess%(NV% - 1)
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
1440 REM Ask for a whole number from lo% to hi%
1450 DEF FNask_number(q$, d%, lo%, hi%)
1460 LOCAL v%
1470 REPEAT
1480   v% = VAL FNask$(q$, STR$(d%))
1490   IF v% < lo% OR v% > hi% THEN PRINT "Give a number from ";lo%;" to ";hi%
1500 UNTIL v% >= lo% AND v% <= hi%
1510 = v%
1520 REM
1530 DEF FNmin(a%, b%)
1540 IF a% < b% THEN = a%
1550 = b%
1560 REM
2000 REM ===== The MNIST files (IDX format) =====
2010 REM An images file starts with 4 numbers of 4 bytes: 2051, the count,
2020 REM 28 and 28. Then 784 bytes for each image, a pixel from 0 to 255 in
2030 REM each. A labels file starts with 2049 and the count, then 1 byte
2040 REM (the digit) for each image.
2050 REM
2060 REM Check the 2 files of a set, and give the number of images
2070 DEF FNcheck_set(s$)
2080 LOCAL n%, f$
2090 f$ = s$ + "-images-idx3-ubyte"
2100 fi% = FNopen(f$, 2051, "images")
2110 n% = FNword(fi%)
2120 IF FNword(fi%) <> 28 OR FNword(fi%) <> 28 THEN ERROR 200, "The images are not 28 x 28: " + f$
2130 CLOSE #fi% : fi% = 0
2140 f$ = s$ + "-labels-idx1-ubyte"
2150 fl% = FNopen(f$, 2049, "labels")
2160 IF FNword(fl%) <> n% THEN ERROR 200, "The number of labels is not the number of images: " + f$
2170 CLOSE #fl% : fl% = 0
2180 = n%
2190 REM
2200 REM Open a file and check its first number
2210 DEF FNopen(f$, magic%, kind$)
2220 LOCAL h%
2230 h% = OPENIN f$
2240 IF h% = 0 THEN ERROR 214, "File not found: " + f$
2250 IF EXT#h% < 8 THEN CLOSE #h% : ERROR 200, "Not an MNIST " + kind$ + " file: " + f$
2260 IF FNword(h%) <> magic% THEN CLOSE #h% : ERROR 200, "Not an MNIST " + kind$ + " file: " + f$
2270 = h%
2280 REM
2290 REM A number of 4 bytes, with the high byte first
2300 DEF FNword(h%)
2310 LOCAL i%, v
2320 FOR i% = 1 TO 4 : v = v * 256 + BGET#h% : NEXT
2330 = v
2340 REM
2350 REM Read n% images of the set s$ into x() and y(), one batch at a time,
2360 REM and keep each batch. The batches of the set get the numbers from
2370 REM base% + 1. For the test set, label%() keeps each digit.
2380 DEF PROCread_set(base%, s$, n%)
2390 LOCAL b%, i%, j%, d%, every%, t0%
2400 PRINT "Reading ";n%;" images from ";dir$;"/";s$;" ";
2410 fi% = OPENIN(dir$ + "/" + s$ + "-images-idx3-ubyte")
2420 fl% = OPENIN(dir$ + "/" + s$ + "-labels-idx1-ubyte")
2430 FOR i% = 1 TO 16 : d% = BGET#fi% : NEXT
2440 FOR i% = 1 TO 8 : d% = BGET#fl% : NEXT
2450 every% = (n% DIV B%) DIV 10 : IF every% < 1 THEN every% = 1
2460 t0% = TIME
2470 FOR b% = 1 TO n% DIV B%
2480   y() = 0
2490   FOR i% = 0 TO B% - 1
2500     FOR j% = 0 TO 783 : x(i%, j%) = BGET#fi% / 255 : NEXT
2510     d% = BGET#fl%
2520     IF d% > 9 THEN ERROR 200, "A label is not a digit: " + STR$(d%)
2530     y(i%, d%) = 1
2540     IF base% > 0 THEN label%((b% - 1) * B% + i%) = d%
2550   NEXT
2560   PROCnn_store(base% + b%)
2570   IF b% MOD every% = 0 THEN PRINT ".";
2580 NEXT
2590 CLOSE #fi% : CLOSE #fl% : fi% = 0 : fl% = 0
2600 PRINT " ";FNfix$((TIME - t0%) / 100, 1);" s"
2610 ENDPROC
2620 REM
3000 REM ===== Read the network line =====
3010 REM Fill n%() and act%(), and set L% to the number of layers after the
3020 REM inputs. Give an empty string, or the first fault in the line.
3030 DEF FNparse$(s$)
3040 LOCAL i%, k%, l%, c%, w$, a$, e$
3050 k% = -1 : s$ += " "
3060 REPEAT
3070   i% = INSTR(s$, " ")
3080   w$ = LEFT$(s$, i% - 1) : s$ = MID$(s$, i% + 1)
3090   IF w$ <> "" THEN k% += 1 : IF k% <= MAXL% THEN word$(k%) = w$
3100 UNTIL s$ = ""
3110 IF k% < 1 THEN = "Give the inputs and 1 or more layers, for example 784 128:relu 10:softmax"
3120 IF k% > MAXL% THEN = "Too many layers: the limit is " + STR$(MAXL%)
3130 l% = -1
3140 REPEAT
3150   l% += 1
3160   w$ = word$(l%) : a$ = "" : c% = INSTR(w$, ":")
3170   IF c% THEN a$ = MID$(w$, c% + 1) : w$ = LEFT$(w$, c% - 1)
3180   n%(l%) = VAL w$
3190   IF STR$(n%(l%)) <> w$ OR n%(l%) < 1 OR n%(l%) > 1024 THEN e$ = "Bad node count (1 to 1024): " + word$(l%)
3200   IF e$ = "" AND l% = 0 AND a$ <> "" THEN e$ = "The inputs have no activation: " + word$(l%)
3210   IF e$ = "" AND l% > 0 THEN e$ = FNcheck_act$(l%, a$, l% = k%)
3220 UNTIL l% = k% OR e$ <> ""
3230 IF e$ <> "" THEN = e$
3240 IF n%(0) <> 784 OR n%(k%) <> 10 THEN = "The network has 784 inputs and 10 outputs"
3250 L% = k% : shape$ = STR$(n%(0))
3260 FOR l% = 1 TO L% : shape$ += " -> " + STR$(n%(l%)) + " " + actname$(act%(l%)) : NEXT
3270 = ""
3280 REM
3290 REM Set act%(l%) from the name a$. Give the fault, or an empty string.
3300 DEF FNcheck_act$(l%, a$, out%)
3310 LOCAL i%
3320 IF a$ = "" THEN = "Give an activation for layer " + STR$(l%) + ", for example " + STR$(n%(l%)) + ":relu"
3330 act%(l%) = 0
3340 FOR i% = 1 TO 5 : IF actname$(i%) = a$ THEN act%(l%) = i%
3350 NEXT
3360 IF act%(l%) = 0 THEN = "Unknown activation: " + a$
3370 IF act%(l%) = 5 AND NOT out% THEN = "Softmax is only for the output layer"
3380 = ""
3390 REM
4000 REM ===== Write the code of the layers and the batches, and INSTALL it =====
4010 REM The arrays of layer l: w (weights) and b (biases), with g (gradient),
4020 REM m and v (Adam averages) and u (the change) for each. a (outputs,
4030 REM x() for layer 0 and p() for the last layer), d (error), f (slope of
4040 REM the activation), t (a transposed) and wt (w transposed). Batch c of
4050 REM the images is in bxc() and its targets in byc().
4060 DEF PROCbuild
4070 LOCAL l%, c%
4080 REM One row of x(), y() and p() for each image of a batch
4090 DIM x(B% - 1, 783), y(B% - 1, 9), p(B% - 1, 9), one(B% - 1, 0), onet(0, B% - 1)
4100 one() = 1 : onet() = 1 : k = 1 / B%
4110 REM The "./" keeps the file in the current folder for INSTALL
4120 lib$ = "./mnistlayers" + STR$(TIME) + ".tmp"
4130 gen% = OPENOUT lib$
4140 PROCemit("REM The layers of " + shape$ + ", from mnist.bas")
4150 PROCemit("REM A whole-array expression runs from left to right:")
4160 PROCemit("REM p() - y() * k is (p - y) * k.")
4170 PROCemit("DEF PROCnn_dim")
4180 FOR l% = 1 TO L% : PROCgen_dim(l%) : NEXT
4190 FOR c% = 1 TO KT% + KV%
4200   PROCemit("DIM bx" + STR$(c%) + FNsize$(B%, 784) + ", by" + STR$(c%) + FNsize$(B%, 10))
4210 NEXT
4220 PROCemit("ENDPROC")
4230 PROCemit("DEF PROCnn_init")
4240 PROCemit("LOCAL r%, c%")
4250 FOR l% = 1 TO L% : PROCgen_init(l%) : NEXT
4260 PROCemit("ENDPROC")
4270 PROCgen_batches("store", "bx%() = x() : by%() = y()")
4280 PROCgen_batches("fetch", "x() = bx%() : y() = by%()")
4290 PROCemit("DEF PROCnn_forward")
4300 FOR l% = 1 TO L% : PROCgen_forward(l%) : NEXT
4310 PROCemit("ENDPROC")
4320 PROCemit("DEF PROCnn_backward")
4330 PROCgen_backward
4340 PROCemit("ENDPROC")
4350 PROCemit("DEF PROCnn_update(s)")
4360 FOR l% = 1 TO L% : PROCgen_adam("w" + STR$(l%)) : PROCgen_adam("b" + STR$(l%)) : NEXT
4370 PROCemit("ENDPROC")
4380 CLOSE #gen% : gen% = 0
4390 INSTALL lib$
4400 OSCLI "DELETE " + lib$
4410 ENDPROC
4420 REM
4430 DEF PROCemit(t$)
4440 PRINT #gen%, t$
4450 ENDPROC
4460 REM
4470 REM PROCnn_store(c%) or PROCnn_fetch(c%): a CASE with a WHEN for each
4480 REM batch. In s$, each % is the number of the batch.
4490 DEF PROCgen_batches(n$, s$)
4500 LOCAL c%, t$, i%
4510 PROCemit("DEF PROCnn_" + n$ + "(c%)")
4520 PROCemit("CASE c% OF")
4530 FOR c% = 1 TO KT% + KV%
4540   t$ = s$
4550   REPEAT
4560     i% = INSTR(t$, "%")
4570     IF i% THEN t$ = LEFT$(t$, i% - 1) + STR$(c%) + MID$(t$, i% + 1)
4580   UNTIL i% = 0
4590   PROCemit("WHEN " + STR$(c%) + " : " + t$)
4600 NEXT
4610 PROCemit("ENDCASE")
4620 PROCemit("ENDPROC")
4630 ENDPROC
4640 REM
4650 REM The name of the outputs of layer l%
4660 DEF FNa$(l%)
4670 IF l% = 0 THEN = "x"
4680 IF l% = L% THEN = "p"
4690 = "a" + STR$(l%)
4700 REM
4710 REM The size text "(r,c)" of an array
4720 DEF FNsize$(r%, c%) = "(" + STR$(r% - 1) + "," + STR$(c% - 1) + ")"
4730 REM
4740 REM TRUE if layer l% needs the slope of its activation: each hidden
4750 REM layer that is not linear, and an output layer of tanh or relu. The
4760 REM loss of sigmoid, softmax and linear outputs makes the error p - y.
4770 DEF FNslope(l%)
4780 IF l% < L% THEN = act%(l%) <> 4
4790 = act%(l%) = 2 OR act%(l%) = 3
4800 REM
4810 DEF PROCgen_dim(l%)
4820 LOCAL l$, w$, b$, r$
4830 l$ = STR$(l%)
4840 w$ = FNsize$(n%(l% - 1), n%(l%)) : b$ = FNsize$(1, n%(l%)) : r$ = FNsize$(B%, n%(l%))
4850 PROCemit("DIM w" + l$ + w$ + ", gw" + l$ + w$ + ", mw" + l$ + w$ + ", vw" + l$ + w$ + ", uw" + l$ + w$)
4860 PROCemit("DIM b" + l$ + b$ + ", gb" + l$ + b$ + ", mb" + l$ + b$ + ", vb" + l$ + b$ + ", ub" + l$ + b$)
4870 PROCemit("DIM d" + l$ + r$ + ", t" + l$ + FNsize$(n%(l% - 1), B%))
4880 IF l% < L% THEN PROCemit("DIM a" + l$ + r$)
4890 IF FNslope(l%) THEN PROCemit("DIM f" + l$ + r$)
4900 IF l% > 1 THEN PROCemit("DIM wt" + l$ + FNsize$(n%(l%), n%(l% - 1)))
4910 ENDPROC
4920 REM
4930 REM Random start weights from -s to s. Relu layers use s = SQR(6 / in)
4940 REM (He), the others s = SQR(6 / (in + out)) (Glorot). The biases are 0.
4950 DEF PROCgen_init(l%)
4960 LOCAL s
4970 s = SQR(6 / (n%(l% - 1) + n%(l%)))
4980 IF act%(l%) = 3 THEN s = SQR(6 / n%(l% - 1))
4990 PROCemit("FOR r% = 0 TO " + STR$(n%(l% - 1) - 1) + " : FOR c% = 0 TO " + STR$(n%(l%) - 1) + " : w" + STR$(l%) + "(r%, c%) = (FNrand * 2 - 1) * " + STR$(s) + " : NEXT : NEXT")
5000 ENDPROC
5010 REM
5020 REM a = (outputs of the last layer) . w + one . b, then the activation
5030 DEF PROCgen_forward(l%)
5040 LOCAL a$, l$
5050 a$ = FNa$(l%) : l$ = STR$(l%)
5060 PROCemit(a$ + "() = " + FNa$(l% - 1) + "() . w" + l$ + "() : " + a$ + "() += one() . b" + l$ + "()")
5070 CASE act%(l%) OF
5080   WHEN 1 : PROCemit("MATSIGMOID " + a$ + "(), " + a$ + "()")
5090   WHEN 2 : PROCemit("MATTANH " + a$ + "(), " + a$ + "()")
5100   WHEN 3 : PROCemit("MATRELU " + a$ + "(), " + a$ + "()")
5110   WHEN 5 : PROCemit("MATSOFTMAX " + a$ + "(), " + a$ + "()")
5120 ENDCASE
5130 ENDPROC
5140 REM
5150 REM From the last layer back to the first: the gradients gw and gb, and
5160 REM the error d of the layer before
5170 DEF PROCgen_backward
5180 LOCAL l%, l$, m$
5190 PROCemit("d" + STR$(L%) + "() = p() - y() * k")
5200 IF FNslope(L%) THEN PROCgen_slope(L%)
5210 FOR l% = L% TO 1 STEP -1
5220   l$ = STR$(l%) : m$ = STR$(l% - 1)
5230   PROCemit("MATTRANSPOSE t" + l$ + "(), " + FNa$(l% - 1) + "()")
5240   PROCemit("gw" + l$ + "() = t" + l$ + "() . d" + l$ + "() : gb" + l$ + "() = onet() . d" + l$ + "()")
5250   IF l% > 1 THEN PROCemit("MATTRANSPOSE wt" + l$ + "(), w" + l$ + "() : d" + m$ + "() = d" + l$ + "() . wt" + l$ + "()")
5260   IF l% > 1 THEN IF FNslope(l% - 1) THEN PROCgen_slope(l% - 1)
5270 NEXT
5280 ENDPROC
5290 REM
5300 REM f = the slope of the activation at the outputs a, then d = d * f
5310 DEF PROCgen_slope(l%)
5320 LOCAL a$, f$
5330 a$ = FNa$(l%) + "()" : f$ = "f" + STR$(l%) + "()"
5340 CASE act%(l%) OF
5350   WHEN 1 : PROCemit(f$ + " = 1 - " + a$ + " * " + a$)
5360   WHEN 2 : PROCemit(f$ + " = 0 - " + a$ + " * " + a$ + " + 1")
5370   WHEN 3 : PROCemit(f$ + " = " + a$ + " * 1E30 : MATTANH " + f$ + ", " + f$)
5380 ENDCASE
5390 PROCemit("d" + STR$(l%) + "() *= " + f$)
5400 ENDPROC
5410 REM
5420 REM Adam: m = 0.9 m + 0.1 g, v = 0.999 v + 0.001 g g, x -= s m / SQR v
5430 DEF PROCgen_adam(x$)
5440 PROCemit("m" + x$ + "() *= 0.9 : m" + x$ + "() += g" + x$ + "() * 0.1")
5450 PROCemit("v" + x$ + "() *= 0.999 : v" + x$ + "() += g" + x$ + "() * g" + x$ + "() * 0.001")
5460 PROCemit("u" + x$ + "() = v" + x$ + "() ^ 0.5 + 1E-8 : u" + x$ + "() = m" + x$ + "() / u" + x$ + "() : " + x$ + "() -= u" + x$ + "() * s")
5470 ENDPROC
5480 REM
5490 REM A random number from 0 to 1 (Park and Miller). The same seed gives
5500 REM the same start weights and the same order of batches in each run.
5510 DEF FNrand
5520 seed *= 16807
5530 seed -= INT(seed / 2147483647) * 2147483647
5540 = seed / 2147483647
5550 REM
6000 REM ===== Training =====
6010 DEF PROCtrain
6020 LOCAL e%, b%, i%, j%, every%, step%
6030 FOR b% = 1 TO KT% : order%(b%) = b% : NEXT
6040 every% = KT% DIV 10 : IF every% < 1 THEN every% = 1
6050 PRINT
6060 PRINT "Network: ";shape$;"  (";FNcount;" weights and biases)"
6070 PRINT "Training on ";NT%;" images in batches of ";B%;", ";epochs%;" epochs, Adam rate ";rate$
6080 t0% = TIME
6090 FOR e% = 1 TO epochs%
6100   PROCshuffle
6110   sum = 0 : hits% = 0 : seen% = 0
6120   FOR b% = 1 TO KT%
6130     PROCnn_fetch(order%(b%))
6140     PROCnn_forward
6150     PROCtally
6160     PROCnn_backward
6170     step% += 1
6180     PROCnn_update(rate * SQR(1 - 0.999 ^ step%) / (1 - 0.9 ^ step%))
6190     IF b% MOD every% = 0 THEN PROCprogress(e%, b%)
6200   NEXT
6210   test = FNtest
6220   PRINT "Epoch ";e%;" done: test accuracy ";FNfix$(test * 100, 2);"%"
6230 NEXT
6240 time% = TIME - t0% : IF time% < 1 THEN time% = 1
6250 ENDPROC
6260 REM
6270 REM A new random order of the batches (Fisher and Yates)
6280 DEF PROCshuffle
6290 LOCAL i%, j%, t%
6300 FOR i% = KT% TO 2 STEP -1
6310   j% = INT(FNrand * i%) + 1
6320   t% = order%(i%) : order%(i%) = order%(j%) : order%(j%) = t%
6330 NEXT
6340 ENDPROC
6350 REM
6360 REM Add the loss and the correct answers of the batch in p() to the sums
6370 REM since the last progress line
6380 DEF PROCtally
6390 LOCAL i%, j%, q
6400 FOR i% = 0 TO B% - 1
6410   IF FNdigit(i%) = FNtarget(i%) THEN hits% += 1
6420   FOR j% = 0 TO 9
6430     q = p(i%, j%)
6440     CASE act%(L%) OF
6450       WHEN 1
6460         q = FNclip(q) : IF y(i%, j%) > 0.5 THEN sum -= LN q ELSE sum -= LN(1 - q)
6470       WHEN 5
6480         IF y(i%, j%) > 0.5 THEN sum -= LN FNclip(q)
6490       OTHERWISE
6500         sum += (q - y(i%, j%)) ^ 2 / 10
6510     ENDCASE
6520   NEXT
6530 NEXT
6540 seen% += B%
6550 ENDPROC
6560 REM
6570 REM The digit that the network gives for row i% of p(): the largest output
6580 DEF FNdigit(i%)
6590 LOCAL j%, d%
6600 FOR j% = 1 TO 9 : IF p(i%, j%) > p(i%, d%) THEN d% = j%
6610 NEXT
6620 = d%
6630 REM
6640 REM The correct digit for row i% of y()
6650 DEF FNtarget(i%)
6660 LOCAL j%, d%
6670 FOR j% = 1 TO 9 : IF y(i%, j%) > y(i%, d%) THEN d% = j%
6680 NEXT
6690 = d%
6700 REM
6710 DEF FNclip(q)
6720 IF q < 1E-12 THEN = 1E-12
6730 IF q > 1 - 1E-12 THEN = 1 - 1E-12
6740 = q
6750 REM
6760 DEF PROCprogress(e%, b%)
6770 LOCAL t%
6780 t% = TIME - t0% : IF t% < 1 THEN t% = 1
6790 PRINT "Epoch ";e%;FNpad$(STR$(b% * 100 DIV KT%), 5);"%";FNpad$(STR$(b% * B%), 7);" images";
6800 PRINT "  loss ";FNfix$(sum / seen%, 4);"  accuracy ";FNpad$(FNfix$(hits% * 100 / seen%, 1), 5);"%";
6810 PRINT FNpad$(STR$(INT(((e% - 1) * NT% + b% * B%) * 100 / t%)), 7);" images a second"
6820 sum = 0 : hits% = 0 : seen% = 0
6830 ENDPROC
6840 REM
6850 REM The part of the test images that the network reads correctly. Keep
6860 REM each answer in guess%().
6870 DEF FNtest
6880 LOCAL c%, i%, n%, k%
6890 FOR c% = 1 TO KV%
6900   PROCnn_fetch(KT% + c%)
6910   PROCnn_forward
6920   FOR i% = 0 TO B% - 1
6930     guess%(n%) = FNdigit(i%)
6940     IF guess%(n%) = label%(n%) THEN k% += 1
6950     n% += 1
6960   NEXT
6970 NEXT
6980 = k% / NV%
6990 REM
7000 DEF FNcount
7010 LOCAL l%, c%
7020 FOR l% = 1 TO L% : c% += (n%(l% - 1) + 1) * n%(l%) : NEXT
7030 = c%
7040 REM
7050 REM ===== The result =====
7060 REM 6 test digits as text pictures: up to 3 that the network reads
7070 REM wrongly, then correct ones. 2 pictures go side by side.
7080 DEF PROCshow
7090 LOCAL i%, n%, m%
7100 PRINT
7110 PRINT "Result: test accuracy ";FNfix$(test * 100, 2);"% on ";NV%;" images that the network did not see in training"
7120 PRINT "Time: ";FNfix$(time% / 100, 1);" s for ";epochs%;" epochs"
7130 PRINT
7140 m% = 6 : IF NV% < m% THEN m% = NV%
7150 DIM pick%(m% - 1), pic$(13, 1)
7160 FOR i% = 0 TO NV% - 1
7170   IF n% < 3 AND n% < m% AND guess%(i%) <> label%(i%) THEN pick%(n%) = i% : n% += 1
7180 NEXT
7190 FOR i% = 0 TO NV% - 1
7200   IF n% < m% AND guess%(i%) = label%(i%) THEN pick%(n%) = i% : n% += 1
7210 NEXT
7220 FOR i% = 0 TO n% - 1 STEP 2
7230   PROCpicture(pick%(i%), 0)
7240   IF i% + 1 < n% THEN PROCpicture(pick%(i% + 1), 1) ELSE PROCblank(1)
7250   PROCprint_pair(pick%(i%), i% + 1 < n%, pick%(FNmin(i% + 1, n% - 1)))
7260 NEXT
7270 ENDPROC
7280 REM
7290 REM Put test image i% in pic$(0 to 13, s%): 14 rows of 28 characters.
7300 REM Each character shows the mean of 2 pixels, one above the other.
7310 DEF PROCpicture(i%, s%)
7320 LOCAL r%, c%, row%, v
7330 PROCnn_fetch(KT% + i% DIV B% + 1)
7340 row% = i% MOD B%
7350 FOR r% = 0 TO 13
7360   pic$(r%, s%) = ""
7370   FOR c% = 0 TO 27
7380     v = (x(row%, r% * 56 + c%) + x(row%, r% * 56 + 28 + c%)) / 2
7390     pic$(r%, s%) += MID$(" .:-=+*#%@", INT(v * 9.99) + 1, 1)
7400   NEXT
7410 NEXT
7420 ENDPROC
7430 REM
7440 DEF PROCblank(s%)
7450 LOCAL r%
7460 FOR r% = 0 TO 13 : pic$(r%, s%) = "" : NEXT
7470 ENDPROC
7480 REM
7490 DEF PROCprint_pair(a%, two%, b%)
7500 LOCAL r%
7510 PRINT FNlabel$(a%);
7520 IF two% THEN PRINT "    ";FNlabel$(b%) ELSE PRINT
7530 FOR r% = 0 TO 13
7540   PRINT "|";pic$(r%, 0);"|";
7550   IF two% THEN PRINT "  |";pic$(r%, 1);"|" ELSE PRINT
7560 NEXT
7570 PRINT
7580 ENDPROC
7590 REM
7600 REM The heading of a picture, 30 characters wide
7610 DEF FNlabel$(i%)
7620 LOCAL s$
7630 s$ = "read " + STR$(guess%(i%)) + ", correct " + STR$(label%(i%))
7640 IF guess%(i%) <> label%(i%) THEN s$ += "  WRONG"
7650 = s$ + STRING$(30 - LEN s$, " ")
7660 REM
7670 REM x with d% decimal places, as text: FNfix$(0.5, 3) is "0.500"
7680 DEF FNfix$(x, d%)
7690 LOCAL n, s$
7700 n = INT(ABS x * 10 ^ d% + 0.5) : s$ = STR$(n)
7710 IF LEN s$ <= d% THEN s$ = STRING$(d% + 1 - LEN s$, "0") + s$
7720 s$ = LEFT$(s$, LEN s$ - d%) + "." + RIGHT$(s$, d%)
7730 IF x < 0 AND n > 0 THEN s$ = "-" + s$
7740 = s$
7750 REM
7760 REM s$ with spaces before it, to a length of n%
7770 DEF FNpad$(s$, n%)
7780 IF LEN s$ >= n% THEN = s$
7790 = STRING$(n% - LEN s$, " ") + s$
7800 REM
8000 REM ===== Errors =====
8010 REM ON ERROR OFF first, so that an error here cannot start this again
8020 DEF PROCfail
8030 ON ERROR OFF
8040 IF gen% THEN CLOSE #gen% : gen% = 0
8050 IF fi% THEN CLOSE #fi% : fi% = 0
8060 IF fl% THEN CLOSE #fl% : fl% = 0
8070 PRINT
8080 IF ERR = 17 THEN PRINT "Stopped" ELSE PRINT "Error ";ERR;": ";REPORT$;" at line ";ERL
8090 ENDPROC
