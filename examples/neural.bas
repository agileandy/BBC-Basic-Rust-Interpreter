10 REM NEURAL: a neural network learns 3 shapes, in extended BBC BASIC
20 REM
30 REM Type  CHAIN "examples/neural.bas"  (or the full path of the file)
40 REM and choose 1 for the text view. Or start the IDE with the file,
50 REM press Ctrl-R and choose 2 to see the network learn in colour.
60 REM The program writes neural_models.json in the current folder.
70 REM
80 REM The extensions in use: INSTALL, structures, arrays of structures,
90 REM whole-array arithmetic, the matrix product ".", MATTANH,
100 REM MATSIGMOID, MATTRANSPOSE, SUM, lists, maps, FOR EACH, JSON files,
110 REM JSON paths, NOTE, UPPER$, REPORT$ and compound assignment.
120 REM
130 ON ERROR PROCfail : END
140 INSTALL "lib/numbers"
150 INSTALL "lib/strings"
160 PROCsetup
170 PROCmenu
180 FOR shape% = 1 TO cfg.shapes%
190   PROCmake_data(shape%)
200   PROCinit_weights
210   PROCtrain(shape%)
220   PROCrecord(shape%)
230 NEXT
240 PROCsave_models
250 PROCcheck_reload(1)
260 PROCsummary
270 PROCfanfare
280 END
290 REM
300 REM The settings of the network
310 DATA 160, 8, 0.1, 0.9, 600, 2024, neural_models.json
320 DATA ring, xor, moons
330 REM
1000 REM ===== Setup: the settings, the data and the matrices =====
1010 DEF PROCsetup
1020 DIM cfg{points%, hidden%, rate, momentum, epochs%, seed, file$, shapes%, frames%}
1030 READ cfg.points%, cfg.hidden%, cfg.rate, cfg.momentum, cfg.epochs%, cfg.seed, cfg.file$
1040 cfg.shapes% = 3
1050 DIM shape$(cfg.shapes%)
1060 FOR s% = 1 TO cfg.shapes% : READ shape$(s%) : NEXT
1070 N% = cfg.points% : H% = cfg.hidden%
1080 REM One record for each point of the data
1090 DIM pt{(N% - 1) x, y, c%}
1100 REM The inputs have a third column of 1s, so that w1 holds the biases
1110 DIM x(N% - 1, 2), xt(2, N% - 1), y(N% - 1, 0)
1120 DIM w1(2, H% - 1), v1(2, H% - 1), g1(2, H% - 1)
1130 DIM z1(N% - 1, H% - 1), a1(N% - 1, H% - 1), a1t(H% - 1, N% - 1)
1140 DIM da(N% - 1, H% - 1), d1(N% - 1, H% - 1)
1150 DIM w2(H% - 1, 0), v2(H% - 1, 0), g2(H% - 1, 0), w2t(0, H% - 1)
1160 DIM z2(N% - 1, 0), p(N% - 1, 0), d2(N% - 1, 0)
1170 history = NEWLIST : results = NEWMAP : models = NEWMAP
1180 ENDPROC
1190 REM
1200 REM ===== The menu, and the grid of points for the map =====
1210 DEF PROCmenu
1220 LOCAL r%, c%, i%
1230 PRINT "NEURAL: a neural network in extended BBC BASIC"
1240 PRINT "A network of ";H%;" hidden cells learns 3 shapes from ";N%;" points."
1250 PRINT
1260 PRINT "  1  Text view (the command prompt)"
1270 PRINT "  2  Graphics view (the IDE)"
1290 INPUT "View (1 or 2)", view%
1300 REM Each reply other than 2 gives the text view
1310 graphics% = (view% = 2)
1320 IF graphics% THEN gw% = 40 : gh% = 40 : cfg.frames% = 30 ELSE gw% = 48 : gh% = 20 : cfg.frames% = 10
1330 gn% = gw% * gh%
1340 DIM gx(gn% - 1, 2), gz(gn% - 1, H% - 1), ga(gn% - 1, H% - 1)
1350 DIM gzo(gn% - 1, 0), gp(gn% - 1, 0), cell%(gn% - 1)
1360 FOR r% = 0 TO gh% - 1
1370   FOR c% = 0 TO gw% - 1
1380     i% = r% * gw% + c%
1390     gx(i%, 0) = (c% + 0.5) * 2 / gw% - 1
1400     gx(i%, 1) = 1 - (r% + 0.5) * 2 / gh%
1410     gx(i%, 2) = 1
1420   NEXT
1430 NEXT
1440 ENDPROC
1450 REM
2000 REM ===== The data: 3 shapes, from a random generator with a seed =====
2010 DEF PROCmake_data(s%)
2020 LOCAL i%, c%, px, py, r, t
2030 seed = cfg.seed + s%
2040 FOR i% = 0 TO N% - 1
2050   REPEAT
2060     px = FNrand * 2 - 1 : py = FNrand * 2 - 1 : c% = -1
2070     CASE shape$(s%) OF
2080       WHEN "ring"
2090         r = SQR(px * px + py * py)
2100         IF r < 0.45 THEN c% = 1 ELSE IF r > 0.6 AND r < 0.95 THEN c% = 0
2110       WHEN "xor"
2120         IF ABS px > 0.12 AND ABS py > 0.12 THEN c% = -(px * py > 0)
2130       WHEN "moons"
2140         c% = i% MOD 2 : t = FNrand * PI
2150         IF c% = 1 THEN px = -0.3 + 0.65 * COS t : py = -0.15 + 0.65 * SIN t
2160         IF c% = 0 THEN px = 0.3 + 0.65 * COS t : py = 0.15 - 0.65 * SIN t
2170         px += (FNrand - 0.5) * 0.15 : py += (FNrand - 0.5) * 0.15
2180     ENDCASE
2190   UNTIL c% >= 0
2200   pt{(i%)}.x = px : pt{(i%)}.y = py : pt{(i%)}.c% = c%
2210   x(i%, 0) = px : x(i%, 1) = py : x(i%, 2) = 1 : y(i%, 0) = c%
2220 NEXT
2230 MATTRANSPOSE xt(), x()
2240 ENDPROC
2250 REM
2260 DEF PROCinit_weights
2270 LOCAL r%, c%
2280 FOR r% = 0 TO 2
2290   FOR c% = 0 TO H% - 1 : w1(r%, c%) = (FNrand * 2 - 1) * 1.5 : NEXT
2300 NEXT
2310 FOR r% = 0 TO H% - 1 : w2(r%, 0) = FNrand * 2 - 1 : NEXT
2320 b2 = 0 : vb = 0 : v1() = 0 : v2() = 0
2330 LISTCLEAR history
2340 ENDPROC
2350 REM
2360 REM A random number from 0 to 1 (Park and Miller). The same seed gives
2370 REM the same data each run.
2380 DEF FNrand
2390 seed *= 16807
2400 seed -= INT(seed / 2147483647) * 2147483647
2410 = seed / 2147483647
2420 REM
3000 REM ===== The network: each step is a few matrix statements =====
3010 DEF PROCforward
3020 z1() = x() . w1() : MATTANH a1(), z1()
3030 z2() = a1() . w2() : z2() += b2 : MATSIGMOID p(), z2()
3040 ENDPROC
3050 REM
3060 REM The same network on the grid of the map
3070 DEF PROCpredict
3080 gz() = gx() . w1() : MATTANH ga(), gz()
3090 gzo() = ga() . w2() : gzo() += b2 : MATSIGMOID gp(), gzo()
3100 ENDPROC
3110 REM
3120 REM One step of gradient descent with momentum, on all points at once
3130 DEF PROCstep
3140 PROCforward
3150 d2() = p() - y() : d2() /= N%
3160 MATTRANSPOSE a1t(), a1() : g2() = a1t() . d2() : gb = SUM(d2())
3170 MATTRANSPOSE w2t(), w2() : da() = d2() . w2t()
3180 d1() = a1() * a1() : d1() = 1 - d1() : d1() = d1() * da()
3190 g1() = xt() . d1()
3200 v1() *= mom : v1() -= g1() * rate : w1() += v1()
3210 v2() *= mom : v2() -= g2() * rate : w2() += v2()
3220 vb = vb * mom - gb * rate : b2 += vb
3230 ENDPROC
3240 REM
3250 DEF PROCtrain(s%)
3260 LOCAL e%, every%
3270 rate = cfg.rate : mom = cfg.momentum
3280 every% = cfg.epochs% DIV cfg.frames%
3290 PROCbegin_view(s%)
3300 FOR e% = 1 TO cfg.epochs%
3310   PROCstep
3320   IF e% MOD every% = 0 THEN PROCreport(e%)
3330 NEXT
3340 PROCend_view(s%)
3350 ENDPROC
3360 REM
3370 DEF PROCreport(e%)
3380 PROCforward
3390 loss = FNloss : acc = FNaccuracy
3400 LISTADD history, loss
3410 IF graphics% THEN PROCdraw_frame(e%) ELSE PROCprint_progress(e%)
3420 SOUND 1, -8, FNpitch(acc), 2
3430 ENDPROC
3440 REM
3450 REM The cross-entropy loss of the last forward pass
3460 DEF FNloss
3470 LOCAL i%, q, s
3480 FOR i% = 0 TO N% - 1
3490   q = p(i%, 0)
3500   IF q < 1E-7 THEN q = 1E-7 ELSE IF q > 1 - 1E-7 THEN q = 1 - 1E-7
3510   IF y(i%, 0) = 1 THEN s -= LN q ELSE s -= LN(1 - q)
3520 NEXT
3530 = s / N%
3540 REM
3550 REM The part of the points that the network puts in the correct class
3560 DEF FNaccuracy
3570 LOCAL i%, k%
3580 FOR i% = 0 TO N% - 1
3590   IF (p(i%, 0) >= 0.5) = (y(i%, 0) = 1) THEN k% += 1
3600 NEXT
3610 = k% / N%
3620 REM
3630 REM A higher note for a better accuracy: from C4 up 2 octaves
3640 DEF FNpitch(a)
3650 a = FNclamp(a, 0.5, 1)
3660 = NOTE("C4") + INT((a - 0.5) * 48) * 4
3670 REM
3680 REM A number of 0 or more as text with d% decimal places: "0.4123"
3690 DEF FNfix$(v, d%)
3700 LOCAL f$
3710 f$ = STR$(INT(v * 10 ^ d% + 0.5))
3720 IF LEN f$ <= d% THEN f$ = STRING$(d% + 1 - LEN f$, "0") + f$
3730 = LEFT$(f$, LEN f$ - d%) + "." + RIGHT$(f$, d%)
3740 REM
4000 REM ===== The text view =====
4010 DEF PROCbegin_view(s%)
4020 IF graphics% THEN PROCbegin_graphics(s%) : ENDPROC
4030 PRINT
4040 PRINT "Shape ";s%;" of ";cfg.shapes%;": ";UPPER$(shape$(s%))
4050 PRINT "epoch    loss   accuracy"
4060 ENDPROC
4070 REM
4080 DEF PROCprint_progress(e%)
4090 LOCAL bar%
4100 bar% = INT(acc * 20 + 0.5)
4110 PRINT FNpadleft$(STR$(e%), 5);FNpadleft$(FNfix$(loss, 4), 8);
4120 PRINT FNpadleft$(FNfix$(acc * 100, 1), 9);"%  [";STRING$(bar%, "#");STRING$(20 - bar%, ".");"]"
4130 ENDPROC
4140 REM
4150 DEF PROCend_view(s%)
4160 IF graphics% THEN PROCend_graphics(s%) : ENDPROC
4170 PROCprint_map
4180 ENDPROC
4190 REM
4200 REM The map of the network: "#" and "+" are class 1, "." and " " class 0.
4210 REM An "o" is a point of class 1, and an "x" a point of class 0.
4220 DEF PROCprint_map
4230 LOCAL i%, r%, c%, row$
4240 PROCpredict
4250 FOR i% = 0 TO gn% - 1 : cell%(i%) = INT(gp(i%, 0) * 3.999) : NEXT
4260 FOR i% = 0 TO N% - 1
4270   c% = INT((pt{(i%)}.x + 1) / 2 * gw%) : r% = INT((1 - pt{(i%)}.y) / 2 * gh%)
4280   IF c% >= 0 AND c% < gw% AND r% >= 0 AND r% < gh% THEN cell%(r% * gw% + c%) = 4 + pt{(i%)}.c%
4290 NEXT
4300 PRINT "+";STRING$(gw%, "-");"+"
4310 FOR r% = 0 TO gh% - 1
4320   row$ = ""
4330   FOR c% = 0 TO gw% - 1 : row$ += MID$(" .+#xo", cell%(r% * gw% + c%) + 1, 1) : NEXT
4340   PRINT "|";row$;"|"
4350 NEXT
4360 PRINT "+";STRING$(gw%, "-");"+"
4365 PRINT " # + class 1    . class 0    o point 1    x point 0"
4370 ENDPROC
4380 REM
5000 REM ===== The graphics view: MODE 1, 4 colours =====
5010 REM The IDE scales the picture and the text screen from the centre by
5020 REM different amounts. Thus the graphics stay in the left half and the
5030 REM text stays in the right half. The map has its corner at (mx%, my%)
5040 REM and a size of ms% graphics units. The loss curve is below it.
5050 DEF PROCbegin_graphics(s%)
5060 MODE 1
5070 mx% = 32 : my% = 400 : ms% = 560
5080 COLOUR 2 : PRINT TAB(22, 2);"NEURAL"
5090 COLOUR 3 : PRINT TAB(22, 3);"extended BBC BASIC"
5100 PRINT TAB(22, 5);"Shape ";s%;" of ";cfg.shapes%
5110 COLOUR 2 : PRINT TAB(22, 6);UPPER$(shape$(s%))
5120 COLOUR 3
5130 PRINT TAB(22, 12);H%;" hidden cells"
5140 PRINT TAB(22, 13);"rate ";cfg.rate;" mom ";cfg.momentum
5150 COLOUR 1 : PRINT TAB(22, 15);"red    = class 1"
5155 COLOUR 2 : PRINT TAB(22, 16);"yellow = point 0"
5160 COLOUR 3 : PRINT TAB(22, 17);"white  = point 1"
5163 PRINT TAB(22, 18);"curve  = loss"
5165 ENDPROC
5170 REM
5180 DEF PROCdraw_frame(e%)
5190 LOCAL r%, c%, cs%
5200 PROCpredict
5210 cs% = ms% DIV gw%
5220 ORIGIN mx%, my%
5230 FOR r% = 0 TO gh% - 1
5240   FOR c% = 0 TO gw% - 1
5250     GCOL 0, -(gp(r% * gw% + c%, 0) >= 0.5)
5260     RECTANGLE FILL c% * cs%, ms% - (r% + 1) * cs%, cs%, cs%
5270   NEXT
5280 NEXT
5290 FOR i% = 0 TO N% - 1
5300   GCOL 0, 2 + pt{(i%)}.c%
5310   CIRCLE FILL (pt{(i%)}.x + 1) / 2 * ms%, (pt{(i%)}.y + 1) / 2 * ms%, 6
5320 NEXT
5330 ORIGIN 0, 0
5340 PROCdraw_curve
5350 COLOUR 3
5360 PRINT TAB(22, 8);"epoch    ";e%;"   "
5370 PRINT TAB(22, 9);"loss     ";FNfix$(loss, 3);"   "
5380 PRINT TAB(22, 10);"accuracy ";FNfix$(acc * 100, 1);"%  "
5390 ENDPROC
5400 REM
5410 REM The loss curve, from the list of the losses
5420 DEF PROCdraw_curve
5430 LOCAL top, k%, cx, cy
5440 GCOL 0, 0 : RECTANGLE FILL 32, 60, 560, 280
5450 GCOL 0, 1 : RECTANGLE 32, 60, 560, 280
5460 top = LISTGET(history, 0)
5470 GCOL 0, 3 : k% = 0
5480 FOR EACH l IN history
5490   cx = 32 + k% * 560 / (cfg.frames% - 1) : cy = 64 + l / top * 270
5500   IF k% = 0 THEN MOVE cx, cy ELSE DRAW cx, cy
5510   k% += 1
5520 NEXT
5530 ENDPROC
5540 REM
5550 DEF PROCend_graphics(s%)
5560 COLOUR 2 : PRINT TAB(22, 20);"Learnt ";UPPER$(shape$(s%))
5570 IF INKEY(150) THEN REM A key or 1.5 seconds go to the next shape
5580 ENDPROC
5590 REM
6000 REM ===== Results: maps and lists, then a JSON file =====
6010 DEF PROCrecord(s%)
6020 LOCAL m, l, r%, c%
6030 m = NEWMAP
6040 MAPPUT m, "hidden", H%
6050 MAPPUT m, "accuracy", acc
6060 MAPPUT m, "loss", loss
6070 l = NEWLIST
6080 FOR r% = 0 TO 2
6090   FOR c% = 0 TO H% - 1 : LISTADD l, w1(r%, c%) : NEXT
6100 NEXT
6110 MAPPUTCOL m, "w1", l
6120 l = NEWLIST
6130 FOR r% = 0 TO H% - 1 : LISTADD l, w2(r%, 0) : NEXT
6140 MAPPUTCOL m, "w2", l
6150 MAPPUT m, "b2", b2
6160 MAPPUTCOL models, shape$(s%), m
6170 MAPPUT results, shape$(s%), acc
6180 ENDPROC
6190 REM
6200 DEF PROCsave_models
6210 SAVEJSON cfg.file$, TOJSON$(models)
6220 IF NOT graphics% THEN PRINT : PRINT "Saved the 3 models in ";cfg.file$
6230 ENDPROC
6240 REM
6250 REM Read a model back from the file, and run it on the same data again
6260 DEF PROCcheck_reload(s%)
6270 LOCAL j$, s$, k%, r%, c%, i%, n%, saved, diff
6280 j$ = LOADJSON$(cfg.file$)
6290 IF NOT JSONVALID(j$) THEN ERROR 150, "Bad JSON"
6300 s$ = shape$(s%)
6310 PROCmake_data(s%)
6320 k% = 0
6330 FOR r% = 0 TO 2
6340   FOR c% = 0 TO H% - 1 : w1(r%, c%) = JSONGET(j$, s$ + ".w1[" + STR$(k%) + "]") : k% += 1 : NEXT
6350 NEXT
6360 n% = JSONLEN(j$, s$ + ".w2")
6370 FOR r% = 0 TO n% - 1 : w2(r%, 0) = JSONGET(j$, s$ + ".w2[" + STR$(r%) + "]") : NEXT
6380 b2 = JSONGET(j$, s$ + ".b2")
6390 PROCforward
6400 saved = JSONGET(j$, s$ + ".loss")
6410 diff = ABS(FNloss - saved)
6420 IF graphics% THEN ENDPROC
6430 PRINT "The file has ";JSONLEN(j$, "");" models:";
6440 FOR i% = 0 TO JSONLEN(j$, "") - 1 : PRINT " ";JSONKEY$(j$, "", i%); : NEXT
6450 PRINT
6460 PRINT "Reloaded ";s$;" (";k% + n% + 1;" weights): accuracy ";FNfix$(FNaccuracy * 100, 1);"%, loss ";FNfix$(FNloss, 4)
6470 IF diff < 1E-6 THEN PRINT "The loss is the same as before the save." ELSE PRINT "The loss changed by ";diff
6480 ENDPROC
6490 REM
6500 DEF PROCsummary
6510 LOCAL row%
6520 IF graphics% THEN row% = 23 : COLOUR 3 : PRINT TAB(22, row%);"Results" ELSE PRINT : PRINT "Results"
6530 FOR EACH k$ IN results
6540   IF graphics% THEN row% += 1 : PRINT TAB(22, row%);
6550   PRINT FNpadright$(k$, 7);FNpadleft$(FNfix$(MAPGET(results, k$) * 100, 1), 6);"%"
6560 NEXT
6570 IF graphics% THEN PRINT TAB(0, 31);
6580 ENDPROC
6590 REM
6600 REM C, E, G and C on channel 1, with an envelope that falls away
6610 DEF PROCfanfare
6620 LOCAL n$
6630 ENVELOPE 1, 1, 0, 0, 0, 0, 0, 0, 126, -4, 0, -2, 126, 80
6640 RESTORE 6690
6650 REPEAT : READ n$
6660   IF n$ <> "end" THEN SOUND 1, 1, NOTE(n$), 4
6670 UNTIL n$ = "end"
6680 ENDPROC
6690 DATA C5, E5, G5, C6, end
6695 REM
7000 REM ===== Errors =====
7010 DEF PROCfail
7020 IF ERR = 17 THEN PRINT : PRINT "Stopped" : ENDPROC
7030 PRINT : PRINT "Error ";ERR;": ";REPORT$;" at line ";ERL
7040 ENDPROC
