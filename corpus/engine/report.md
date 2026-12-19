# Benchmark report

Engines: dot 16.1.0, elk 0.12.0, foregram 1.

Lengths and areas are in hundredths of a pixel, proportion and density in thousandths. Quantiles take the nearest rank, without interpolation: the median is the value of rank ⌈n/2⌉ in increasing order, the 90th percentile that of rank ⌈9n/10⌉, the maximum that of rank n.

## rome (11534 graphs)

| graphs | dot | elk | foregram |
|---|---:|---:|---:|
| laid out and valid | 11534 | 11534 | 11534 |
| refused | 0 | 0 | 0 |

| measure | dot total | dot median | dot 90th | dot max | elk total | elk median | elk 90th | elk max | foregram total | foregram median | foregram 90th | foregram max |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| crossings | 499643 | 22 | 118 | 432 | 763470 | 32 | 184 | 649 | 1017939 | 49 | 234 | 864 |
| shared_segments | 461 | 0 | 0 | 16 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| shared_length | 91754 | 0 | 0 | 15384 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| bends | 0 | 0 | 0 | 0 | 1133892 | 88 | 188 | 306 | 1876604 | 118 | 370 | 1276 |
| edge_length | 13054209643 | 865346 | 2482638 | 5851302 | 21976255593 | 1309656 | 4552713 | 10370421 | 23139438806 | 1602750 | 4240493 | 10447065 |
| longest_edge | 1013885529 | 81078 | 156092 | 380207 | 1398463695 | 109433 | 221488 | 464378 | 1506650152 | 124237 | 212838 | 459943 |
| node_overlaps | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| node_overlap_area | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| edge_node_overlaps | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| label_overlaps | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| width | 1169430750 | 94375 | 173700 | 453755 | 1130495000 | 95350 | 147150 | 247400 | 1694581950 | 134450 | 225100 | 471150 |
| height | 960188200 | 81600 | 124200 | 259100 | 1039753255 | 80025 | 166033 | 243942 | 883409311 | 71000 | 127062 | 477432 |
| area | 103668976581000 | 7643700000 | 17837761500 | 39729248000 | 116199356677600 | 7489370000 | 22394114800 | 39981245850 | 134531205734150 | 10138449450 | 22356000000 | 46798862900 |
| proportion | 15029467 | 1150 | 2170 | 14224 | 15683945 | 1159 | 2238 | 14674 | 26923826 | 2050 | 4017 | 22091 |
| density | 1401669 | 113 | 178 | 378 | 1459618 | 110 | 211 | 558 | 1018005 | 85 | 119 | 259 |
| layer_violations | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| order_violations | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| port_order_violations | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

On the 11534 graphs laid out by both dot and elk, how often each does better, lower being better:

| measure | dot better | equal | elk better |
|---|---:|---:|---:|
| crossings | 9079 | 1504 | 951 |
| bends | 11534 | 0 | 0 |
| edge_length | 10920 | 0 | 614 |
| area | 5718 | 0 | 5816 |

On the 11534 graphs laid out by both dot and foregram, how often each does better, lower being better:

| measure | dot better | equal | foregram better |
|---|---:|---:|---:|
| crossings | 10767 | 640 | 127 |
| bends | 11440 | 94 | 0 |
| edge_length | 11533 | 0 | 1 |
| area | 11059 | 0 | 475 |

On the 11534 graphs laid out by both elk and foregram, how often each does better, lower being better:

| measure | elk better | equal | foregram better |
|---|---:|---:|---:|
| crossings | 9560 | 719 | 1255 |
| bends | 8042 | 279 | 3213 |
| edge_length | 8636 | 0 | 2898 |
| area | 9415 | 0 | 2119 |

## north (1277 graphs)

| graphs | dot | elk | foregram |
|---|---:|---:|---:|
| laid out and valid | 1277 | 1277 | 1277 |
| refused | 0 | 0 | 0 |

| measure | dot total | dot median | dot 90th | dot max | elk total | elk median | elk 90th | elk max | foregram total | foregram median | foregram 90th | foregram max |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| crossings | 75907 | 3 | 140 | 2117 | 69092 | 2 | 105 | 2571 | 88130 | 5 | 127 | 2924 |
| shared_segments | 1444 | 0 | 0 | 154 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| shared_length | 102013 | 0 | 0 | 9972 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| bends | 0 | 0 | 0 | 0 | 91698 | 44 | 162 | 724 | 127573 | 20 | 188 | 4088 |
| edge_length | 1325784074 | 327904 | 2544519 | 31749692 | 2160040837 | 493231 | 4532838 | 47353530 | 1909645629 | 593726 | 3637173 | 35932364 |
| longest_edge | 89929464 | 40197 | 176749 | 544925 | 117753710 | 57400 | 207755 | 729493 | 120828524 | 62429 | 210060 | 760277 |
| node_overlaps | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| node_overlap_area | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| edge_node_overlaps | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| label_overlaps | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| width | 114519332 | 60950 | 202155 | 480955 | 107417150 | 61600 | 162150 | 582800 | 155919550 | 82650 | 238050 | 1079800 |
| height | 87269700 | 46100 | 138400 | 592800 | 87952001 | 47500 | 152878 | 394683 | 102347096 | 56025 | 177077 | 528500 |
| area | 7400106320400 | 3003482700 | 12618645000 | 82716019400 | 8188800454450 | 2836200000 | 16910212500 | 104163227950 | 10589505491150 | 4948700000 | 20288125000 | 80493450000 |
| proportion | 2802544 | 1247 | 5274 | 45373 | 3130944 | 1299 | 4939 | 77967 | 4460814 | 1621 | 7289 | 129721 |
| density | 189944 | 146 | 228 | 519 | 203946 | 154 | 263 | 733 | 117604 | 89 | 134 | 407 |
| layer_violations | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| order_violations | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| port_order_violations | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

On the 1277 graphs laid out by both dot and elk, how often each does better, lower being better:

| measure | dot better | equal | elk better |
|---|---:|---:|---:|
| crossings | 367 | 578 | 332 |
| bends | 1273 | 4 | 0 |
| edge_length | 1173 | 0 | 104 |
| area | 474 | 0 | 803 |

On the 1277 graphs laid out by both dot and foregram, how often each does better, lower being better:

| measure | dot better | equal | foregram better |
|---|---:|---:|---:|
| crossings | 759 | 344 | 174 |
| bends | 1019 | 258 | 0 |
| edge_length | 1263 | 0 | 14 |
| area | 1225 | 0 | 52 |

On the 1277 graphs laid out by both elk and foregram, how often each does better, lower being better:

| measure | elk better | equal | foregram better |
|---|---:|---:|---:|
| crossings | 771 | 412 | 94 |
| bends | 357 | 21 | 899 |
| edge_length | 881 | 0 | 396 |
| area | 1155 | 0 | 122 |

## elk-models (898 graphs)

| graphs | dot | elk | foregram |
|---|---:|---:|---:|
| laid out and valid | 559 | 878 | 130 |
| refused | 339 | 20 | 768 |
| refused with `ENG001` | 0 | 0 | 373 |
| refused with `ENG002` | 0 | 0 | 617 |
| refused with `LYT009` | 3 | 0 | 0 |
| refused with `LYT015` | 0 | 19 | 0 |
| refused with `LYT016` | 310 | 0 | 0 |
| refused with `REF003` | 26 | 1 | 0 |

| measure | dot total | dot median | dot 90th | dot max | elk total | elk median | elk 90th | elk max | foregram total | foregram median | foregram 90th | foregram max |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| crossings | 24150 | 4 | 59 | 5003 | 13218 | 0 | 9 | 3162 | 1 | 0 | 0 | 1 |
| shared_segments | 3823 | 0 | 1 | 1981 | 27416 | 5 | 52 | 2075 | 101 | 0 | 1 | 24 |
| shared_length | 1064845 | 0 | 172 | 327371 | 250660286 | 8850 | 197200 | 56422732 | 525194 | 0 | 8028 | 80000 |
| bends | 0 | 0 | 0 | 0 | 31075 | 13 | 68 | 906 | 435 | 0 | 8 | 56 |
| edge_length | 322273004 | 146165 | 791612 | 42143887 | 551715996 | 116286 | 873328 | 43506155 | 8997533 | 32984 | 135901 | 660463 |
| longest_edge | 19205312 | 17518 | 77230 | 679590 | 50625553 | 24717 | 127300 | 1245867 | 2495376 | 8246 | 36170 | 162947 |
| node_overlaps | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| node_overlap_area | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| edge_node_overlaps | 91 | 0 | 0 | 19 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| label_overlaps | 0 | 0 | 0 | 0 | 6 | 0 | 0 | 3 | 1 | 0 | 0 | 1 |
| width | 30655260 | 40276 | 125599 | 1281621 | 63929677 | 50400 | 145000 | 1304600 | 3325941 | 16003 | 57000 | 134001 |
| height | 24148727 | 34800 | 91800 | 490500 | 31753544 | 23267 | 73317 | 789800 | 2067118 | 7500 | 52361 | 203683 |
| area | 2842890457983 | 1614265000 | 7611681000 | 241379464500 | 5505599937874 | 1334400000 | 7798677068 | 387651453200 | 74914170703 | 96050006 | 1075500000 | 11442881394 |
| proportion | 109343629 | 1014 | 4279 | 40393000 | 126141212 | 1973 | 5453 | 22012000 | 416406859 | 2445 | 8002000 | 88012000 |
| density | 82326 | 107 | 324 | 1000 | 154473 | 153 | 368 | 1000 | 15269 | 0 | 377 | 1000 |
| layer_violations | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| order_violations | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| port_order_violations | 6502 | 2 | 29 | 303 | 22 | 0 | 0 | 4 | 0 | 0 | 0 | 0 |

On the 548 graphs laid out by both dot and elk, how often each does better, lower being better:

| measure | dot better | equal | elk better |
|---|---:|---:|---:|
| crossings | 3 | 215 | 330 |
| bends | 449 | 99 | 0 |
| edge_length | 87 | 35 | 426 |
| area | 120 | 8 | 420 |

On the 130 graphs laid out by both dot and foregram, how often each does better, lower being better:

| measure | dot better | equal | foregram better |
|---|---:|---:|---:|
| crossings | 0 | 110 | 20 |
| bends | 53 | 77 | 0 |
| edge_length | 117 | 9 | 4 |
| area | 117 | 3 | 10 |

On the 130 graphs laid out by both elk and foregram, how often each does better, lower being better:

| measure | elk better | equal | foregram better |
|---|---:|---:|---:|
| crossings | 0 | 130 | 0 |
| bends | 8 | 51 | 71 |
| edge_length | 118 | 9 | 3 |
| area | 124 | 3 | 3 |

## mcd (4 graphs)

| graphs | dot | elk | foregram |
|---|---:|---:|---:|
| laid out and valid | 4 | 4 | 4 |
| refused | 0 | 0 | 0 |

| measure | dot total | dot median | dot 90th | dot max | elk total | elk median | elk 90th | elk max | foregram total | foregram median | foregram 90th | foregram max |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| crossings | 23 | 1 | 20 | 20 | 16 | 1 | 13 | 13 | 16 | 1 | 13 | 13 |
| shared_segments | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| shared_length | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| bends | 0 | 0 | 0 | 0 | 40 | 8 | 18 | 18 | 48 | 8 | 31 | 31 |
| edge_length | 325186 | 41156 | 213915 | 213915 | 579350 | 97542 | 356713 | 356713 | 543976 | 83406 | 328255 | 328255 |
| longest_edge | 57568 | 7658 | 32846 | 32846 | 105270 | 18909 | 45767 | 45767 | 75707 | 15126 | 28841 | 28841 |
| node_overlaps | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| node_overlap_area | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| edge_node_overlaps | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| label_overlaps | 16 | 1 | 10 | 10 | 30 | 0 | 20 | 20 | 17 | 0 | 13 | 13 |
| width | 109100 | 26400 | 31300 | 31300 | 158300 | 29600 | 69200 | 69200 | 126700 | 30800 | 35700 | 35700 |
| height | 244000 | 30200 | 95200 | 95200 | 212722 | 30400 | 98122 | 98122 | 295421 | 32400 | 118821 | 118821 |
| area | 6887920000 | 860700000 | 2973500000 | 2973500000 | 8861483000 | 899840000 | 4221200000 | 4221200000 | 9647029700 | 1065960000 | 4241909700 | 4241909700 |
| proportion | 2520 | 329 | 970 | 970 | 3636 | 974 | 1207 | 1207 | 2518 | 300 | 1015 | 1015 |
| density | 1875 | 415 | 582 | 582 | 1563 | 338 | 484 | 484 | 1357 | 295 | 395 | 395 |
| layer_violations | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| order_violations | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| port_order_violations | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

On the 4 graphs laid out by both dot and elk, how often each does better, lower being better:

| measure | dot better | equal | elk better |
|---|---:|---:|---:|
| crossings | 0 | 3 | 1 |
| bends | 4 | 0 | 0 |
| edge_length | 4 | 0 | 0 |
| area | 4 | 0 | 0 |

On the 4 graphs laid out by both dot and foregram, how often each does better, lower being better:

| measure | dot better | equal | foregram better |
|---|---:|---:|---:|
| crossings | 0 | 3 | 1 |
| bends | 4 | 0 | 0 |
| edge_length | 4 | 0 | 0 |
| area | 4 | 0 | 0 |

On the 4 graphs laid out by both elk and foregram, how often each does better, lower being better:

| measure | elk better | equal | foregram better |
|---|---:|---:|---:|
| crossings | 0 | 4 | 0 |
| bends | 1 | 1 | 2 |
| edge_length | 1 | 0 | 3 |
| area | 4 | 0 | 0 |
