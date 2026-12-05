#!/usr/bin/env python3
"""gap_ledger.py <missing_described.txt> -- tally the giac gap ledger's buckets (crates/cas-giac/README.md ## Tests).

Buckets of missing_described.txt (gap_describe.py missing), from R1.8-003, re-checked in 1.8 T2:
N new module, P plotting, S syntax, I I/O / TI screens / GUI, M ML/music/geodesy,
D already a README departure, A alias/inert spelling/option of a built name, C computational, existing module.
C, A, D and M are keyed by an entry's first name; N, P, S and I by line ranges of the 2026-11-26 list
(giac 1.9.0 aide_cas, en.txt at 1.8 T2;
kept as crates/cas-giac/gap/missing_described-2026-11-26.txt). The script fails when a line has no bucket or two, or a named entry
is missing, so a changed list (new giac, new names) shows up instead of shifting the counts.

Plotting sub-ledger (PLOT, 2.9 T4, Lific CAS-DOC-63 §10): every P line has one status, `built` (line:builtin, the
builtin a name in en.txt's [builtins]), `departure` (recorded "not built"), or out of gen 2 with its reason:
G5 turtle/animations, G6 geometry, pixel (R249), interactive_plotode (R249), R257, R261. French spellings (R112)
are aliases on built or G5 lines, not lines of their own. The script also fails when a P line has no status or
two, a status names a non-P line, or a built builtin is not in en.txt; it prints the status counts after the buckets.
"""
import os
import sys

NAMED = {
    "C": "REDIM back taux_accroissement shift_phase linabs GF stft istft hht envelope border non_recursive_normal "
         "semi_augment root range roots simult newMat Fill avgRC multinomial shift upper lower format additionally "
         "atan2 a2q basis changebase has lin moyal order q2a choice hasard suppress trn truncate divis fmod modf "
         "dayofweek period boxcar tri sinc addtable box_constraints",
    "A": "besselY besselJ fadeev rdiv maple_ifactors Int subs getType list polynom parfrac base array Inverse at "
         "Det ' Hilbert /% %/ div Nullspace expln ! Rref | mod Fourier",
    "D": "QR LU confrac Factor Gcd Resultant xcas_mode python_compat Quo Rem gbasis_reinject rur_gbasis",
    "M": "tonnetz neural_network train MSE geodetic2ecef ecef2geodetic",
}
RANGES = {
    "N": "13-16 31 42-43 50 53-68 70-73 107-127 131-341 346-350 352 355 415-417 448 454 464-470 479-480 485 490 "
         "493 501-502 510-511 515-519 531 534 537-541 550-555 557-559 563-568 573 577 599-600 607 615-616 619-621 "
         "650 658-659 661 667-672 704 707 710-714 763-764 774-776 779-975 977-997",
    "P": "3 7-8 17 20-29 39-40 44 48 51-52 69 74 82-105 342-345 353 391-395 403-405 408-410 433 436 455-459 "
         "472-474 481-484 486-489 491-492 535 579-596 618 622-627 629-647 666 695-703 731-746 752 762 767-768",
    "S": "4 18-19 32 37 41 75-81 128-130 360 369-370 378-388 390 396 406 412 430 447 450-451 453 494 499 503-505 "
         "507-508 513 521-522 524 526 528-530 532-533 536 543-544 560-562 598 608 610 612-614 617 651-652 665 "
         "673 676-691 694 709 717-719 721-723 727-730 747-748",
    "I": "30 33-36 45 351 356-358 361-366 371-376 389 397-402 420-421 425-427 429 434 437-440 442-446 452 506 509 "
         "514 520 523 546-548 576 603-606 648-649 653 662-663 674-675 705-706 708 720 753-761 777-778 1004",
}
PLOT_BUILT = (
    "3:batons 7:bezier 8:plotcdf 17:unfactored 20:plotarea 21:plotinequation 22:plotdensity 27:pie 28:bar_plot "
    "29:listplot 48:imfplot 342:grid_paper 343:line_paper 344:triangle_paper 345:dot_paper 391:DrawInv "
    "392:LineHorz 393:Line 394:LineVert 395:plot3d 403:polygonplot 404:polygonscatterplot 405:scatterplot "
    "408:plotcontour 409:xstep 455:logistic_regression_plot 456:linear_regression_plot "
    "457:logarithmic_regression_plot 458:polynomial_regression_plot 459:power_regression_plot "
    "472:exponential_regression_plot 473:histogram 474:boxwhisker 579:thickness 580:axes 581:style 582:title "
    "583:gl_texture 584:gl_shownames 585:gl_showaxes 586:gl_quaternion 588:gl_ortho 589:gl_x 590:axis "
    "591:gl_xtick 592:gl_x_axis_unit 593:gl_x_axis_color 594:gl_x_axis_name 595:legend 596:labels 618:plotparam "
    "622:plot 623:plotfunc 624:plotimplicit 625:plotfield 627:plotode 629:plotpolar 630:rgb 631:hsv 632:rgb2hsv "
    "633:hsv2rgb 634:rgb2xyz 635:xyz2rgb 636:colormap 697:Ox_2d_unit_vector 698:Oy_2d_unit_vector "
    "699:Ox_3d_unit_vector 700:Oy_3d_unit_vector 701:Oz_3d_unit_vector 702:frame_2d 703:frame_3d 731:display "
    "732:point_width_1 733:line_width_1 734:dash_line 735:rhombus_point 736:hidden_name 737:filled 738:filled_1 "
    "739:filled_2 740:filled_3 741:filled_4 742:filled_5 743:filled_6 744:white 745:quadrant1 752:plotseq "
    "762:plotproba 767:plotwav 768:plotspectrum"
)
PLOT = {
    "departure": "746",
    "G5": "23-26 51 74 82-105",
    "G6": "39-40 52 353 410 433 481-484 486-489 491-492 666",
    "pixel": "436 535 637-647",
    "interactive_plotode": "626",
    "R257": "695-696",
    "R261": "44 69 587",
}
EN_TXT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "crates", "cas-lang", "names", "en.txt")


def lines_of(spec):
    for part in spec.split():
        a, _, b = part.partition("-")
        yield from range(int(a), int(b or a) + 1)


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    rows = [l.rstrip("\n") for l in open(sys.argv[1], encoding="utf-8")]
    first = [r.split(" | ")[0].split()[0] if r.split(" | ")[0].split() else r.split(" | ")[0] for r in rows]
    where = {}
    for b, spec in RANGES.items():
        for n in lines_of(spec):
            where.setdefault(n, []).append(b)
    bad = 0
    for b, names in NAMED.items():
        for name in names.split():
            hits = [i + 1 for i, f in enumerate(first) if f == name]
            if not hits:
                print(f"named {b} entry {name!r} not in the list"); bad += 1
            for n in hits:
                where.setdefault(n, []).append(b)
    for n in range(1, len(rows) + 1):
        bs = where.get(n, [])
        if len(bs) != 1:
            print(f"line {n} ({first[n - 1]}): buckets {bs or 'none'}"); bad += 1
    extra = [n for n in where if n > len(rows)]
    if extra:
        print(f"ranges past the end: {extra[:5]}"); bad += 1
    counts = {}
    for n in range(1, len(rows) + 1):
        for b in where.get(n, []):
            counts[b] = counts.get(b, 0) + 1
    print(" ".join(f"{b}={counts.get(b, 0)}" for b in "NPSIMDAC"), f"total={len(rows)}")
    bad += plot_ledger(first)
    sys.exit(1 if bad else 0)


def builtin_names():
    names, sec = set(), None
    for l in open(EN_TXT, encoding="utf-8"):
        l = l.split("#")[0].strip()
        if l.startswith("["):
            sec = l
        elif sec == "[builtins]" and ":" in l:
            names.update(l.partition(":")[2].split())
    return names


def plot_ledger(first):
    p_lines = set(lines_of(RANGES["P"]))
    known = builtin_names()
    status = {}
    bad = 0
    for pair in PLOT_BUILT.split():
        n, _, name = pair.partition(":")
        status.setdefault(int(n), []).append("built")
        if name not in known:
            print(f"plot line {n}: built builtin {name!r} not in en.txt [builtins]"); bad += 1
    for s, spec in PLOT.items():
        for n in lines_of(spec):
            status.setdefault(n, []).append(s)
    for n in sorted(status):
        if n not in p_lines:
            print(f"plot status {status[n]} names line {n}, not a P line"); bad += 1
    for n in sorted(p_lines):
        ss = status.get(n, [])
        if len(ss) != 1:
            print(f"plot line {n} ({first[n - 1]}): statuses {ss or 'none'}"); bad += 1
    counts = {}
    for n in p_lines:
        for s in status.get(n, []):
            counts[s] = counts.get(s, 0) + 1
    print(" ".join(f"{s}={counts.get(s, 0)}" for s in ["built", *PLOT]), f"P={len(p_lines)}")
    return bad


if __name__ == "__main__":
    main()
