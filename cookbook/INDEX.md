<!-- Cookbook index. One line per entry, appended by tools/cookbook_add.sh. Grep this file by tag or title; never read it whole; never read an entry you did not find here. -->
<!-- C<nnnn> | <title> | <tags> | <date> | <phase>/<task> | origin: <source section or report id> -->
C0001 | Performance A/B on CI with the Workload workflow | benchmarks,ci,workload,gh | 2026-11-22 | - | gen3.2 memory benchmarks-on-ci.md
C0002 | Diagnosing slow, hanging or OOM fuzz inputs | fuzz,gdb,ci,debugging,timeout,oom | 2026-11-22 | - | gen3.2 memory ci-diagnostics-with-gdb.md
C0003 | Run CI's stable clippy locally (nightly is the default) | clippy,toolchain,ci,lint | 2026-11-22 | - | gen3.2 memory ci-on-github.md
C0004 | gh API rate limit: one slow watcher per run | gh,ci,rate-limit,watch | 2026-11-22 | - | gen3.2 memory ci-on-github.md
C0005 | Locating an eval fuzz panic and replaying it locally | fuzz,eval,panic,replay,cargo-fuzz,backtrace | 2026-11-22 | 1.1/T1 | T1 CAS-525
C0006 | Numeric oracle tests: closed form first, oracle only inside its own error | giac,oracle,numeric,tolerance,bvpsolve,departures | 2026-11-22 | 1.1/T2 | CAS-520 boundary_values
C0007 | giac error answers: caseval prints GIAC_ERROR: <msg>, the CLI a quoted string | giac,oracle,departures,errors,caseval | 2026-11-22 | 1.2/T2 | CAS-526 ezgcd departures
C0008 | Option names that are builtin aliases lower to the builtin's symbol | giac,options,aliases,names,lowering,convert | 2026-11-22 | 1.2/T3 | CAS-529 convert options
C0009 | Matching giac's exact output: port its source, prove with a Python prototype | giac,oracle,source,port,prototype,debian | 2026-11-22 | 1.2/T4 | CAS-538/539 VAS, sturmseq
C0010 | Numeric tests on complex balls: compare Re and Im, never Abs | ball,complex,abs,indeterminate,oracle,numeric,tests | 2026-11-22 | 1.2/T4 | CAS-538 complexroot CI 45065408627
C0011 | Adding a session setting on the Digits precedent | settings,session,digits,lower,oracle | 2026-11-22 | 1.2/T5 | T5.c1 all_trig_solutions, with_sqrt
C0012 | Certified complex roots by real Krawczyk on the 2n real system | krawczyk,complex,roots,newton,cfsolve,certified | 2026-11-22 | 1.2/T5 | T5.c2 cfsolve
C0013 | Comparing a complex ball with a close value by parts, never by Abs | ball,complex,oracle,comparison,numeric | 2026-11-22 | 1.2/T5 | T5.c3 complex_solving tests
C0014 | giac answers that depend on random state: seed inside the same input | giac,oracle,flaky,random,nlpsolve,ci | 2026-11-22 | 1.2/T5 | CI 45070842403 nonlinear_programs
C0015 | giac CLI and libgiac answers differ: copy departure rows from the oracle's own output | giac,oracle,departures,caseval,libgiac,bezoutian | 2026-11-22 | 1.2/T6 | T6.c1 rootof, bezoutian rows
C0016 | Natives taking equations match Equation and Equal | equation,native,lowering,cas-core | 2026-11-23 | 1.2/T8 | syst2mat oracle failure
C0017 | giac row reductions: RREF_GUESS, islesscomplexthan pivots, _ref in ti89.cc | giac,rref,ref,pivot,keep_pivot,bareiss,egvl,source | 2026-11-23 | 1.2/T9 | T9.c1 ref, keep_pivot
C0018 | Exact oracle text from libgiac via Python ctypes caseval (no cargo test) | giac,oracle,caseval,ctypes,libgiac,departures | 2026-11-23 | 1.2/T9 | T9.c2 rat_jordan departure rows
C0019 | Fuzz timeout with no limit hit: bound the product of limits | fuzz,timeout,limits,polynomial,power | 2026-11-23 | 1.2/T11 | CAS-547
C0020 | Porting giac's C integer code: truncated %, signed invmod, standalone rustc check | giac,port,prototype,integer,rustc | 2026-11-23 | 1.3/T2 | CAS-552 bernoulli_mod, CAS-548 chrem
C0021 | libgiac PARI failures abort the process after the call: test risky rows alone | giac,oracle,pari,crash,libgiac | 2026-11-23 | 1.3/T2 | CAS-551 is_prime
C0022 | Stays-unevaluated tests: write the input in canonical orderless order | test,unevaluated,orderless,cas-core | 2026-11-23 | 1.3/T2 | CAS-548 chrem stays row
C0023 | Oracle rows for a sequence-valued builtin: bracket the input | oracle,giac,sequence,makesuite | 2026-11-23 | 1.3/T3 | CAS-557
C0024 | giac list ports: no conjugation in vector products; NULL unquoted in oracle rows | giac,oracle,dot,multiply,subsop,NULL | 2026-11-23 | 1.3/T3 | CAS-558
C0025 | giac in-place heap commands: port libstdc++ stl_heap, return the stored value | giac,port,heap,in-place,crash | 2026-11-23 | 1.3/T3 | CAS-560
C0026 | giac forms the evaluator re-merges: return Hold, oracle by value after release | giac,oracle,hold,evaluator,departures | 2026-11-23 | 1.3/T4 | CAS-562 powexpand
C0027 | giac epsilon is 1e-12 by default; its boundary drifts in the shared oracle | giac,oracle,epsilon,float,epsilon2zero | 2026-11-23 | 1.3/T5 | T5.c1 CAS-569
C0028 | Fuzz-fed natives: compare decimals by to_f64 and total_cmp, never Float::to_rational | fuzz,float,panic,clippy,native | 2026-11-23 | 1.3/T5 | T5.c1 CAS-569
C0029 | Expression shapes natives meet: Range in x=a..b, Dirac derivatives, Abs of products, Times[-1,Plus] | native,cas-core,lowering,dirac,abs,range | 2026-11-23 | 1.3/T5 | T5.c2 CAS-570/572/573
C0030 | giac function answers: compare them applied, not printed (hidden ` x` param) | giac,oracle,function,lambda,clippy | 2026-11-23 | 1.3/T6 | T6.c1 CAS-577
C0031 | Gosper with symbolic parameters: per-factor resultants, B-A degree; WZ certificate via multiplier | gosper,sum,resultant,wz,performance | 2026-11-23 | 1.3/T6 | T6.c2 CAS-580
C0032 | Oracle rows on factored/signed rational answers: compare normal(ours - giac) | giac,oracle,equal,rational | 2026-11-23 | 1.3/T6 | T6.c2
C0033 | Reading giac calculus answers back: diff(f,x,2), $K_n constants, sequences, Together on radicals | giac,oracle,diff,symbols,together | 2026-11-23 | 1.3/T6 | T6.c3 CAS-575
C0034 | giac tabvar/tabsign: step_func_ reductions, columns and dedupe | giac,tabvar,tabsign,variation,port,source | 2026-11-23 | 1.3/T7 | CAS-582 T7.c2 prototype
C0035 | giac convex: symbolic Bunch-Kaufman ldl; giac's ldl command as oracle | giac,convex,ldl,bunch-kaufman,hessian,port,oracle | 2026-11-23 | 1.3/T7 | CAS-583 T7.c1
C0036 | Oracle cell compares: giac <>, Exp vs E^u, Solve on quotients, primitive conditions | giac,oracle,compare,unequal,exp,solve,format | 2026-11-23 | 1.3/T7 | CAS-581..583 T7.c3
C0037 | giac port traps: coeff highest-first, quoted '/' in lists, return false prints 0 | giac,port,coeff,quote,kovacic,prototype | 2026-11-23 | 1.3/T8 | CAS-584 T8.c1
C0038 | Kovacic port: list-form oracle rows, algebraic poles, systems by monomials | giac,oracle,dsolve,kovacic,quote,together,limits | 2026-11-23 | 1.3/T8 | CAS-584 T8.c2
C0039 | giac risch port: helper behaviours, the :693 flaw, tower ties | giac,risch,port,prototype,integrate,tower,gcd | 2026-11-23 | 1.3/T9 | CAS-585 T9.c1
C0040 | CI-only tests of a big port: one test per row group collecting every failure | tests,ci,port,oracle,risch,commit | 2026-11-23 | 1.3/T9 | CAS-585 T9.c3
C0041 | Zero-testing exp expressions: exponent atoms to fresh symbols, then Together | exp,zero-test,together,integrate,risch,derivative | 2026-11-23 | 1.3/T9 | CAS-585 T9.c6
C0042 | Ported natives indexing arguments: guard kernel arity at entry | fuzz,eval,panic,arity,risch,native | 2026-11-23 | 1.3/T11 | Fuzz 45172144522 risch Exp[]
C0043 | Fuzz numeric mismatch: check the harness side first; complex integrands by both parts | fuzz,harness,complex,fourier,nintegrate,triage | 2026-11-23 | 1.3/T11 | Fuzz 45178885251, 45136885779
C0044 | giac garbage answers change between runs: departure rows check ours only | giac,oracle,departures,nondeterministic,garbage | 2026-11-23 | 1.4/T2 | CAS-589 rombergt on a*x
C0045 | Oracle rows comparing our balls with giac's [lo..hi] intervals | giac,interval,ball,oracle,convert,overlap | 2026-11-23 | 1.4/T3 | T3.c2 CAS-592 convert interval
C0046 | Porting a float iteration to rounded Rationals: round every repeated factor | port,giac,newton,rational,rounding,iteration | 2026-11-23 | 1.4/T3 | T3.c3 CAS-591 newton
C0047 | Decimals in full-form unit tests as hex floats; caseval's ' | ' is a newline | tests,float,decimal,fullform,caseval,departures | 2026-11-23 | 1.4/T4 | T4.c1 CAS-593
C0048 | Recurrences over Expr on symbolic inputs: cap the point count, not only the work | fuzz,timeout,limits,interpolation,symbolic | 2026-11-23 | 1.4/T4 | T4.c3 CAS-595
C0049 | giac piecewise answers in oracle rows: branch pairs, conditions by sampling | giac,oracle,piecewise,conditions,tests | 2026-11-23 | 1.4/T5 | T5.c1 CAS-596 bspline
C0050 | giac symbolic linsolve: free parameters make comparisons skip, port the skip | giac,port,linsolve,prototype,tpsolve | 2026-11-23 | 1.4/T6 | CAS-598 tpsolve zero supply
C0051 | Remez exchange: giac's one-peak-per-zero-interval step fails; use a full exchange | remez,minimax,approximation,giac,port | 2026-11-23 | 1.4/T7 | CAS-599
C0052 | Eval fuzz plain vs traced disagree at a limit: cache order, not a bug | fuzz,eval,harness,recursion-limit,cache,stamps,triage | 2026-11-24 | 1.4/T9 | Fuzz 45285948112, T9.c1 2a70d96
C0053 | Per-cache-hit side data (warnings, trace steps) needs its own count bound; OOM triage via addr2line | fuzz,oom,cache,memo,warnings,trace,limits,addr2line | 2026-11-24 | 1.4/T9 | Fuzz 45293145351, T9.c2
C0054 | Subresultant gcd: gamma/lc-scale the last remainder before its primitive part | gcd,subresultant,cas-poly,fuzz,timeout,content,performance | 2026-11-24 | 1.4/T9 | Fuzz 45304609232, T9.c5 8a82c52
C0055 | Euclid over Z[i] (and other field-backed rings): round the quotient in the ring from leading bits | gcd,gaussian,euclid,cas-num,fuzz,timeout,performance,rounding | 2026-11-24 | 1.4/T9 | Fuzz 45311134759, T9.c6 8c9ca3e
C0056 | Stays tests check head and warnings; feasibility checks split equalities | test,unevaluated,oracle,equation,cas-core | 2026-11-24 | 1.5/T2 | T2.c1 CAS-600 lpsolve stays
C0057 | giac branch and bound port: GMI cuts by slack substitution and re-solve; giac's cut rhs bug | giac,port,lpsolve,integer,cuts,branch-and-bound | 2026-11-24 | 1.5/T3 | T3.c1 CAS-602
C0058 | Expr::may_contain is a bloom filter: never assert its negation | tests,expr,symbols,builtins,flaky | 2026-11-24 | 1.5/T4 | CI 45337180530 trigonometric_interpolation
C0059 | Certified KKT points under bounds: one-point ranges; simple inequalities as bounds | nlpsolve,kkt,certified,bounds,branch-and-bound | 2026-11-24 | 1.5/T4 | T4.c2 CAS-605; CI 45337180530 nlpsolve_seeded
C0060 | giac gen arithmetic on mixed exact/float data: an Exact|Float entry enum | giac,port,decimal,exact,prototype | 2026-11-24 | 1.5/T5 | CAS-606
C0061 | Certified global minimiser on an interval: float candidate, ball cover, interval Newton | minimum,certified,krawczyk,cover,brent,find_minimum | 2026-11-24 | 1.5/T6 | T6.c1 CAS-608
C0062 | Iterative float optimisers with a certified stop: test in balls, one shared work budget | frank-wolfe,certified,optimisation,limits,budget,gap | 2026-11-24 | 1.5/T6 | T6.c2 CAS-609
C0063 | A native applying user functions: Expr::apply + ev.eval, N[] for numbers | native,function,apply,eval,random,seed | 2026-11-24 | 1.5/T7 | T7.c1 CAS-610
C0064 | Iterated user steps on balls: exact midpoints, or radii compound | ball,radius,random,iteration,native,annealing | 2026-11-24 | 1.5/T7 | T7.c2 CAS-610; CI 45347780940
C0065 | giac string order is byte order: compare with str::cmp, not Expr's Ord | giac,strings,sort,order,compare | 2026-11-25 | 1.6/T2 | T2.c2 CAS-612 sort on strings
C0066 | A Context input a cached result depends on: a State field set via state_mut | context,cache,stamps,state-id,hook,settings | 2026-11-25 | 1.6/T3 | T3.c1 725956e
C0067 | giac printed answers hide internal shape (inv vs division): probe latex(quote(typed)) | giac,port,prototype,quote,latex,markup,shape | 2026-11-25 | 1.6/T4 | T4.c1 CAS-615
C0068 | Printer departure rows under R74: prototype printer on our lowered shape | giac,port,prototype,departures,printer,markup,mathml | 2026-11-25 | 1.6/T5 | T5.c2 CAS-616
C0069 | giac quoted products nest binary; mathml's aplatir_fois_plus multiplies them out | giac,port,prototype,quote,mathml,shape | 2026-11-25 | 1.6/T5 | T5.c3 CAS-616
C0070 | Settings with a bare value: name() goes through the session, not a native | settings,session,eval,head,native | 2026-11-25 | 1.6/T6 | T6.c1 settings
C0071 | Mode rerouting between natives: split the body; degree-mode trig traps | settings,native,recursion,factor,trig | 2026-11-25 | 1.6/T6 | T6.c2 complex_mode, angle_radian
C0072 | Natives reading data outside State: Eval::volatile, no stamp or memo; Context Debug fields | eval,memo,cache,native,context,clippy,session | 2026-11-25 | 1.6/T7 | T7.c1 CAS-620
C0073 | Writing a cas-core native: Ball path, View matches, Eval::context lifetime | native,cas-core,ball,view,borrow,rust | 2026-11-25 | 1.6/T8 | T8.c1 CAS-622
C0074 | giac's descending sorts are reversed stable ascending (ties reversed) | giac,sort,descending,ties,port | 2026-11-25 | 1.6/T8 | T8.c2 CAS-622
C0075 | giac uppercase HP/TI names are not always aliases (SVL=svl, SVD!=svd): probe both | giac,alias,svd,svl,hp,ti,port | 2026-11-25 | 1.6/T8 | T8.c3 CAS-623
C0076 | New builtins: ASCII-alnum internal names; LISTABLE never broadcasts a scalar; decimal rows within error | builtin,listable,registry,naming,oracle,decimal | 2026-11-25 | 1.6/T8 | T8.c4 CAS-621 CAS-622
C0077 | giac error texts from caseval.py: ' | ' is libgiac's newline on CI | giac,oracle,caseval,errors,ci,departures | 2026-11-25 | 1.7/T2 | CI 45565458930 invalid_calls_stay
C0078 | A CI test job that hangs: cancel the run, diff finished tests against the last green run | ci,tests,hang,gh,debugging,libtest | 2026-11-25 | 1.7/T2 | CI 45565458930 shared_subexpressions
C0079 | Walks over an Expr keep a seen set; a may_contain fast path only hides a tree walk | expr,dag,traversal,bloom,builtins,hang,simplify | 2026-11-25 | 1.7/T2 | T2.c4 2488b71 shared_subexpressions
C0080 | Sorting mixed exact and decimal values: one comparator kind per slice | sort,fuzz,float,total_cmp,panic,native | 2026-11-25 | 1.7/T3 | T3.c1 CAS-626 empirical cdf
C0081 | giac's undef/infinity answers are agreeing rows (infinity reads as ComplexInfinity) | giac,oracle,undef,infinity,departures | 2026-11-25 | 1.7/T3 | T3.c2 CAS-627
C0082 | giac ports and clippy: full binding names; Warning::Native needs &'static str | clippy,port,native,warning,lifetime | 2026-11-25 | 1.7/T3 | T3.c1 T3.c2
C0083 | Together leaves balls untouched: test for a ball before wrapping a numeric result | together,ball,native,decimal,regression | 2026-11-25 | 1.7/T3 | T3.c3 CAS-627
C0084 | giac convolution/FFT lists carry packed-FFT noise: compare within it | giac,fft,convolution,oracle,tolerance,kde | 2026-11-25 | 1.7/T5 | T5.c1 CAS-629 prototype
C0085 | giac's discrete choices made in doubles (bin index, trunc at ties): make them in f64 | giac,rounding,ties,exact,oracle,port,kde | 2026-11-25 | 1.7/T5 | CI 45597160314 kernel_density lists
C0086 | Certified MLE fits from giac's starts: ball Newton, Krawczyk, start fallback | mle,fit,newton,krawczyk,certified,ball,weibull,fitdistr | 2026-11-25 | 1.7/T5 | T5.c3 CAS-629 fitdistr
C0087 | giac answers from random starts: measure seed dependence over many prototype seeds | giac,prototype,random,seed,oracle,kmeans,local-optimum | 2026-11-25 | 1.7/T6 | T6.c1 CAS-630 R1.7-012
C0088 | giac's stored doubles keep 47 fraction bits: floors of decimal products drop by one | giac,double,float,prototype,floor,departures,oracle | 2026-11-25 | 1.7/T7 | T7.c1 f3689ae CAS-631
C0089 | Bit-exact giac ports: pow(x,2) folds, pow(1,NaN), bounded memcpy, last-sample flags | giac,port,prototype,f64,nan,sound | 2026-11-25 | 1.7/T8 | CAS-632
C0090 | Kaiser-windowed sinc tables for resampling: sizing H and L, measuring the response | resample,sinc,kaiser,signal,fft,table | 2026-11-25 | 1.7/T8 | CAS-633
C0091 | Porting GSL routines giac calls: tarball fetch, exact literals, ctypes reference | gsl,giac,port,wavelet,spline,prototype | 2026-11-25 | 1.7/T9 | T9.c1 CAS-634, T9.c2 CAS-635
C0092 | Natives re-approximating symbolic arguments: is_numeric before numeric::approximation | fuzz,timeout,native,approximation,numeric,memo,exponential | 2026-11-25 | 1.7/T11 | Fuzz 45608125834, T11.c1 501c211
C0093 | Decoding an old eval fuzz artifact with its run's harness; reseeding for draws | fuzz,eval,artifact,decode,replay,random,seed,harness | 2026-11-25 | 1.7/T11 | Fuzz 45608125834, 45601609896, T11.c1 951ab6a
C0094 | A new rewrite rule breaks held-form pins in other crates' departure lists: grep first | rules,held,departures,tests,oracle,markup | 2026-11-26 | 1.8/T1 | T1.c1 CAS-636 D/nth
C0095 | Reach-inside wrappers skip held parts of their own head: Together[Together[r]] nests to the recursion limit | fuzz,recursion-limit,together,expand,held,integrate,zero-denominator | 2026-11-26 | 1.8/T1 | Fuzz 45734501868, T1.c2 777f31e CAS-638
C0097 | Clippy on oracle departure tables (split + helper) and Option<Option> natives | clippy,oracle,departures,native,lint | 2026-11-26 | 1.8/T3 | T3.c1 CAS-639
C0098 | Unit-test full forms: no decimals in parse_full_form; capital user names are $A | test,full-form,parse,lowering,cas-lang,ci | 2026-11-26 | 1.8/T3 | T3.c2 CAS-639
C0099 | A new builtin captures a bare word natives match by name: grep it first | builtin,names,lowering,regression,en.txt | 2026-11-26 | 1.8/T4 | T4.c1 CAS-642
C0100 | giac oracle rows: 12-digit decimals need a tolerance; session state is process-global | giac,oracle,tolerance,session,assume,addtable | 2026-11-26 | 1.8/T4 | T4.c1 CAS-640
C0101 | Reproducing giac's ratnormal forms: distribute, never Expand; n/Abs[d] | giac,oracle,together,expand,abs,forms | 2026-11-26 | 1.8/T4 | T4.c2 CAS-640
C0102 | Two coders in one working tree: build in a detached worktree | worktree,parallel,coders,build,shared-tree | 2026-11-26 | 1.8/T5 | T5.c2 CAS-646
C0103 | giac clustering index= traps: silhouette aborts libgiac, message without period | giac,oracle,cluster,kmeans,silhouette,abort,index | 2026-11-26 | 1.8/T5 | T5.c2 CAS-646
C0104 | giac's roundoff doubles (low 5 mantissa bits cleared): mask in double-counting ports | giac,float,double,roundoff,range,port,full-form | 2026-11-26 | 1.8/T5 | T5.c1 CAS-644
C0105 | giac kmeans cluster_crit indices: numeric quirks to reproduce (WG identity, exact det, pivots) | giac,kmeans,cluster,index,port,float,determinant | 2026-11-26 | 1.8/T5 | T5.c3 CAS-646
C0106 | eval SIGSEGV, no artifact: replay cached corpus on CI; bound native recursion with ev.enter | fuzz,eval,sigsegv,stack-overflow,replay,corpus,recursion,native | 2026-11-26 | 1.8/T5 | T5.c4 CAS-640
C0107 | giac's Hilbert transform via our Fourier pair; inert giac heads need a builtin | giac,hilbert,fourier,ifourier,inert,oracle | 2026-11-26 | 1.8/T6 | T6.c1 CAS-648
C0108 | giac's hht bins: top edge in fbins-2; near-zero imaginary part flips inst_freq | giac,hht,fft,bins,ties,oracle,prototype | 2026-11-26 | 1.8/T6 | T6.c2 CAS-648
C0109 | eval fuzz idempotence: limit error on re-eval of the answer is a cache artefact | fuzz,eval,idempotence,recursion,cache,harness | 2026-11-26 | 1.8/T6 | T6.c3 Fuzz 45802274513
C0110 | proptest failure on CI: transcribe the printed cc seed into tests/<file>.proptest-regressions | proptest,regression,ci,oracle,seed | 2026-11-26 | 1.8/T7 | CI 45818464735 random_modgcd
C0111 | giac's univariate modgcd drops the gcd's integer content; gcd, heugcd keep it | giac,gcd,modgcd,oracle,departure,normalisation | 2026-11-26 | 1.8/T7 | CI 45818464735; caseval probes
C0112 | Sweeping a giac predicate (==): generate only true pairs; trunc(x,n<0) and bernoulli_mod p=2 traps | proptest,oracle,giac,equality,symbolic,trunc,sweep | 2026-11-26 | 1.8/T8 | CI 45823905195 random_type
C0113 | giac string answers with quote or backslash do not read back: compare through asc | giac,strings,oracle,sweep,quote,printing | 2026-11-26 | 1.8/T8 | T8.c3 CI 45824175835
C0114 | Sweep inputs: run a generated batch in one giac process; caseval's per-line children hide heap overruns | giac,oracle,crash,heap,caseval,sweep,splice | 2026-11-26 | 1.8/T8 | T8.c3 CI 45824175835 sound SIGABRT
C0115 | Sweeping an optimiser (tpsolve, lpsolve): compare the optimum, check our point feasible; ties are common | giac,oracle,sweep,tpsolve,lpsolve,optimization,ties,proptest,linear_interpolate | 2026-11-26 | 1.8/T8 | T8.c4 random_tpsolve
C0116 | Sweep skip guards test the drawn input, not the strategy flag; giac spaces .. in strings | proptest,oracle,sweep,giac,modgcd,strings,departure | 2026-11-26 | 1.8/T9 | CI 45831113300 random_modgcd, random_words
C0117 | A native's nested Context::eval gets fresh limits: 2^depth on nested arguments | fuzz,eval,timeout,limits,native,approximation,nesting | 2026-11-26 | 1.8/T10 | Fuzz 45856971637, T10.c1, CAS-649
gen1 | Generation 1 entries | see cookbook/gen1/INDEX.md
C0096 | CoefficientList is highest degree first; blind tests read it backwards | coefficientlist,polynomial,test,r74,order | 2026-11-27 | 2.1/T2 | CI 45995577911, T2.c9 9317acb
C0118 | Nesting tests for an approximation guard: keep the inner call held at every level | native,approximation,nesting,test,held,guard | 2026-11-27 | 2.1/T3 | T3.c3 3838e8c CAS-650
C0119 | Pre-CI sweep batch: check giac against an exact reference; lpsolve maximize and markov exactness classes | giac,oracle,sweep,proptest,lpsolve,markov,departure,reference | 2026-11-27 | 2.1/T4 | T4.c1 CI 46030056576 random_lp_objectives
C0120 | Exact poles and residue rules for rational functions (RootsWithMultiplicity, half-plane split) | residue,rational,poles,hilbert,radicals,clippy | 2026-11-27 | 2.1/T5 | T5.c1 CAS-654
C0121 | Oracle sweep where giac is wrong: probe the class with caseval, then skip on an exact predicate | proptest,oracle,sweep,giac,departure,caseval | 2026-11-27 | 2.1/T7 | CI 46055615575 random_is_irreducible
C0122 | Oracle red with no related change: check the giac version (debian:sid, unpinned) | giac,oracle,ci,debian,version,pin | 2026-11-27 | 2.1/T11 | CI 46069824120, T11.c1 99abffd
C0123 | giac sqff takes x^v out first: where the sign of a negative lead goes | giac,sqff,sturmseq,sign,caseval,factor | 2026-11-28 | 2.1/T12 | CAS-661 CI 46047327203
C0124 | Pin a Debian package version in CI from snapshot.debian.org by sha1 | debian,apt,pin,snapshot,ci,giac,oracle | 2026-11-28 | 2.1/T13 | CI 46082504855, 5990fb7
C0125 | Max(1,|b|) stays unevaluated on a ball straddling 1: split tolerance claims | giac,oracle,tolerance,ball,max,less,near | 2026-11-28 | 2.2/T1 | CAS-662 near
C0126 | Never cargo fmt inside fuzz/: it reformats every target | fuzz,fmt,rustfmt,trap | 2026-11-28 | 2.2/T4 | T4.c1 CAS-666
C0127 | rowan token lookup by offset: covering_element, not linear token_at_offset | rowan,cas-lang,performance,fuzz,offset | 2026-11-28 | 2.2/T5 | T5.c1 6bfb89b2 CAS-667
C0128 | Seeded fuzz targets: libFuzzer's seed pass ignores max_total_time; budget seeds x cost | fuzz,libfuzzer,seed,corpus,timeout,ci | 2026-11-28 | 2.2/T5 | Fuzz 46127546893 lang_analysis
C0129 | cas-lang node ranges can hold trailing trivia: expected ranges from the tree | cas-lang,rowan,syntax,range,test,trivia | 2026-11-28 | 2.2/T6 | T6.c1 CI 46145814818 rule_parameters
C0130 | Workspace clippy pedantic: load checks as assert!, doc names in backticks | clippy,pedantic,lint,doc | 2026-11-28 | 2.2/T7 | T7.c1 CAS-669
C0131 | Vetting a new crate pin: scratch crate under resolver 3 and the MSRV, licences from the registry | cargo,dependency,msrv,resolver,licence,pin | 2026-11-28 | 2.3/T1 | 2.3/T1 lsp-server/lsp-types probe
C0132 | fn returning a must_use type: give #[must_use] a reason (local vs CI clippy) | clippy,pedantic,must_use,lint,ci | 2026-11-29 | 2.3/T3 | CI 46198879533 clippy
C0133 | Seeded fuzz target: merge seed once under a tagged cache key; actions/cache is versioned by path | fuzz,libfuzzer,seed,corpus,merge,actions-cache,ci | 2026-11-29 | 2.3/T4 | T4.c1 7bfae337
C0134 | Semantic tokens: per-line split via LineIndex, range as filtered full, cycled fuzz sweep | lsp,semantic-tokens,lineindex,fuzz,cas-lsp | 2026-11-29 | 2.3/T5 | T5.c1 092d388f CAS-676
C0135 | clippy single_range_in_vec_init: test helpers take (start, end) tuples | clippy,tests,ranges | 2026-11-29 | 2.3/T6 | T6.c1
C0136 | SymbolInfo.name is the canonical spelling: alias tests read the written text | cas-lang,symbols,alias,names,lsp,hover | 2026-11-29 | 2.3/T7 | CI 46223841401 hover golden
C0137 | lsp-types untagged responses: [] parses as the first array variant | lsp,lsp-types,serde,untagged,fuzz | 2026-11-29 | 2.3/T8 | T8.c1 CAS-683
C0138 | textmate-grammar-test files written blind: v1 header, <~- for cols 0-1, column check script | textmate,grammar,vscode,ci-only | 2026-11-29 | 2.3/T9 | T9.c1 21442b06
C0139 | Headless Neovim LSP: a cancelled request's answer is seen via client.requests, not the handler | neovim,lsp,cancel,ci,headless,pin | 2026-11-29 | 2.4/T1 | CAS-DOC-61 §23, Neovim v0.12.6 rpc.lua
C0140 | Session interrupt tests: thread + recv_timeout, cfg(test) hook for between statements | interrupt,session,test,thread,timeout,cas-lang | 2026-11-29 | 2.4/T4 | T4.c1 3bbb5c8b, 9a31870f
C0141 | Threaded server tests with no timing: stop right after queuing, accept interrupted or notRun | lsp,thread,test,cancel,interrupt,timing,cas-lsp | 2026-11-29 | 2.4/T5 | T5.c2 d1ec1602
C0142 | Seeded fuzz target: costly work behind script bytes only, not the empty-script default | fuzz,libfuzzer,seed,inited,lsp,ci | 2026-11-29 | 2.4/T7 | Fuzz 46303481332, 46309118476
C0143 | Headless Neovim LSP checks: 'eol' shifts end-of-source diagnostics, hints need a window, null is vim.NIL | neovim,lsp,headless,ci,inlay-hints,diagnostics | 2026-11-29 | 2.4/T8 | T8.c1 89e159e9, CI 46314508752
C0144 | Fuzz OOM with an external oracle: time ours and the oracle apart; skip its exact hang predicate | fuzz,oom,oracle,mpc,mpfr,complex,debugging | 2026-11-29 | 2.4/T11 | CAS-702 Fuzz job 141328495948
C0145 | Time engine steps on CI with a test that fails on purpose (R74) | ci,timing,profile,diagnosis,fuzz,test | 2026-11-30 | 2.4/T12 | T12 0390ce9d/23c88ca6
C0146 | Re-merge one seeded fuzz target via a per-target generation tag in its cache key | fuzz,libfuzzer,seed,corpus,merge,actions-cache,ci | 2026-11-30 | 2.4/T13 | T13 1efa2f4c, Fuzz 46341515936/46347321637
C0147 | giac's form is path-dependent: probe every path before calling ours a defect | giac,oracle,normal,departure,caseval,proptest | 2026-11-30 | 2.5/T2 | CI 46279649203 random_normal, CAS-709
C0148 | Tauri 2: build the frontend and sidecar before cargo clippy/test | tauri,ci,build | 2026-11-30 | 2.5/T3 | -
C0149 | WebKitGTK WebDriver screenshot lags the DOM: wait two animation frames | webdriver,webkit,tauri,e2e,screenshot | 2026-11-30 | 2.5/T3 | -
C0150 | Tauri mockIPC passes the Channel object: stream test messages through onmessage | tauri,vitest,mock | 2026-11-30 | 2.5/T3 | -
C0151 | WebdriverIO 9 browser.keys is a chord: type one character per call | webdriver,wdio,e2e,typing,codemirror | 2026-11-30 | 2.5/T4 | CI 46406213501, T4.c1 34682208
C0152 | @codemirror/lsp-client 6.3 traps: 3 s timeout on all requests, no sync, serverInfo dropped | codemirror,lsp,lsp-client,timeout,semantic-tokens,app | 2026-11-30 | 2.5/T4 | CI 46406213501, T4.c1 34682208
C0153 | tauri-plugin-dialog on tauri 2.13: gtk3 links conflict, use xdg-portal | tauri,dialog,cargo,gtk,links,app | 2026-11-30 | 2.5/T5 | T5.c1 09aa45e6
C0154 | cas-lsp MathML has HTML named entities; XML DOMParser needs them as numeric refs | app,mathml,domparser,xml,entities,cas-lsp | 2026-11-30 | 2.5/T6 | T6.c1 CAS-707
C0155 | WebKitWebDriver refuses a click on a tr: click a td of the row | webdriver,webkit,tauri,e2e,click,table | 2026-11-30 | 2.5/T7 | CI 46450797500, 457e2795
C0156 | Gcd over a field without GcdDomain falls to naive Euclid: subresultants on cleared denominators | gcd,subresultant,cas-poly,fuzz,timeout,quadratic,integrate,performance | 2026-11-30 | 2.5/T11 | Fuzz 46406213471, T11.c1 e43e974e CAS-710
C0157 | Screenshots of a debounced decoration: wait on a freshness attribute, not time | app,e2e,screenshot,semantic-tokens,codemirror,webdriver | 2026-11-30 | 2.5/T14 | T14.c1 c6dac56c CAS-711
C0158 | Wide math in WebKitGTK: inline KaTeX wrap fallback, left-align, KaTeX 0.19 katex-base | app,katex,mathml,wrap,css,webkit | 2026-11-30 | 2.5/T14 | T14.c1 c6dac56c, 616e2b78 CAS-712 CAS-713
C0159 | A rustdoc line starting with > is a quote: clippy doc_lazy_continuation | clippy,rustdoc,doc,lint | 2026-12-01 | 2.6/T2 | T2 878066de CAS-720
C0160 | giac plot oracle: forms that ignore steps, uniform defaults, one pnt per run | giac,plot,oracle,probe,decoder | 2026-12-01 | 2.6/T3 | T3.c1 43d6b928, T3.c2 0f6f08be
C0161 | Curve breaks from ball enclosures: unevaluated jump heads, inward-shrunk hull, depth-first shrink test | plot,ball,interval,enclosure,breaks,sampling | 2026-12-01 | 2.6/T3 | T3.c4 af46566c, T3.c5 1119f98e, CI 46736967277 46739915761
C0162 | giac parametric plots: tstep kept, n+1 samples; list vs complex forms; per-coordinate breaks | giac,plot,parametric,tstep,oracle,breaks | 2026-12-02 | 2.6/T4 | T4.c1 67e9f0ad, probes p5 p6
C0163 | giac paper commands: f64 loops whose item counts flip with 1 ulp; port quirks | giac,plot,paper,oracle,f64,ulp | 2026-12-02 | 2.6/T4 | T4.c2 9680cfae
C0164 | giac's plot attribute word: list A+k rule, mask rules, word values | giac,plot,attribute,oracle,probe | 2026-12-02 | 2.6/T5 | T5.c1 0d693c6f CAS-723
C0165 | Hex tables under clippy pedantic: digit groups vs mistyped_literal_suffixes | clippy,pedantic,lint,literal,port | 2026-12-02 | 2.6/T5 | T5.c2 bfec6ff7 CAS-723
C0166 | New builtins with aide examples: re-pin hidden doc examples; MSRV 1.85 has no f64::next_up | cas-lang,docs,aide,builtin,msrv,f64 | 2026-12-02 | 2.6/T6 | T5 7cf58c21, T6.c1 f9957f10
C0167 | Eval fuzz: verify multiplies a native's budget; exact GramSchmidt swell on orthogonal vectors | fuzz,timeout,verify,budget,gramschmidt,svd,exact | 2026-12-02 | 2.6/T6 | T6.c3 e0032f1c dda7bf6c
C0168 | giac plotarea: misc.cc source, methods, %.3g legend, printed polygon forms | giac,plot,oracle,plotarea,decoder | 2026-12-02 | 2.6/T7 | T7.c1 a9fcbfa8
C0169 | Many contour levels from one interval quadtree: level ranges per cell, shared corners | plot,lattice,contour,interval,quadtree,budget | 2026-12-02 | 2.6/T7 | T7.c2 4f7548e2
C0170 | Trace::verify re-runs sampling natives: make plot steps formal (holds_plot), not smaller budgets | fuzz,timeout,verify,trace,plot,budget | 2026-12-02 | 2.6/T7 | T7.c3 7dfb6796 CAS-732
C0171 | giac plotfield and plotode: grid, scaling, quirks | giac,plot,oracle,plotfield,plotode | 2026-12-02 | 26/T8 | T8.c1 giac source + probes
C0172 | giac plotproba: layout, words, column-sum order | giac,plot,oracle,plotproba,markov | 2026-12-02 | 26/T8 | T8.c2 giac source + probes
C0173 | Step budget per call, not per segment, for integrators in samplers | fuzz,timeout,ode,plot,budget,ndsolve | 2026-12-02 | 26/T8 | T8.c3 CAS-726 plot fuzz timeout
C0174 | Interrupt a cas/plot deterministically: keep an undefined call, define it as a spin in the same run | lsp,thread,test,interrupt,plot,cas-lsp | 2026-12-02 | 2.6/T9 | T9.c2 42108751, CI 46893530685
C0175 | A ball times an exact algebraic stays a product: approximate a numeric input's symbolic fallback | balls,eigenvalues,fuzz,contagion | 2026-12-02 | 2.6/T10 | CAS-733
C0176 | Time a CI-cached fuzz corpus's replay per input: env-gated trace + replay mode | fuzz,inited,replay,timing,corpus,ci,lang_session | 2026-12-02 | 2.6/T10 | replay 46916759767
C0177 | aide_cas lists aliases libgiac does not register (pie): probe each spelling | giac,alias,aide,oracle,names,plot | 2026-12-02 | 2.7/T1 | stats2.cas:16 pie unevaluated
C0178 | giac statistics plots: histogram, bar_plot, camembert rules from misc.cc | giac,plot,statistics,histogram,oracle,port | 2026-12-03 | 2.7/T2 | T2.c1 fdbb2a84 CAS-734
C0179 | giac boxwhisker, scatter family, batons, plotcdf rules; departure rows against an equivalent giac call | giac,plot,statistics,boxwhisker,plotcdf,oracle,departure | 2026-12-03 | 2.7/T3 | T3.c1 224cd3eb, T3.c2 7e23d792 CAS-735
C0180 | Eval fuzz: verify's integer draws make a symbolic degree large; budget symbolic recurrences | fuzz,timeout,verify,budget,orthogonal,expand,corpus | 2026-12-03 | 2.7/T3 | T3.c3 4da2e022 CAS-741
C0181 | giac regression plots: ranges, legend on point and fit, refusals as departures | giac,plot,statistics,regression,oracle,legend | 2026-12-03 | 2.7/T4 | T4.c1 0de2ba66
C0182 | giac surface grids: xstep/ystep/nstep order, 401->677, accumulated f64 rows | giac,plot,surface,grid,oracle,3d,f64 | 2026-12-03 | 2.7/T5 | T5.c1 77c71408 CAS-737
C0183 | Surface holes by enclosure: cached edges, one interior box, row-major budget per call | plot,surface,enclosure,interval,holes,budget,3d | 2026-12-03 | 2.7/T5 | T5.c2 f429a259 CAS-737
C0184 | giac's printed space curve: the oracle parser puts the trailing undef inside the group | giac,plot,oracle,parser,3d,curve | 2026-12-03 | 2.7/T6 | T6 CAS-738, oracle jobs 144071176096 144076308653
C0185 | giac's attribute word on 3D items: as 2D except list colours on curves, legends, texture | giac,plot,attribute,oracle,3d,probe | 2026-12-03 | 2.7/T7 | T7.c2 07b4a713 CAS-739
C0186 | Plot samples: cap the N fallback's precision per sample (huge windows ran Ziv to its cap) | plot,fuzz,timeout,precision,ziv,sampler | 2026-12-03 | 2.7/T7 | T7.c3 e7dcd672 CAS-743
C0187 | Non-finite numbers in fuzzed JSON requests arrive as null: refuse 'not finite a < b' | fuzz,lsp,serde,json,nan,window | 2026-12-03 | 2.7/T8 | T8.c2 73da0658
C0188 | Tauri 2 CSP: allow ipc: in connect-src or IPC silently falls back to postMessage | tauri,csp,ipc,app | 2026-12-04 | 2.8/T2 | CAS-744 a0b3ae4c
C0189 | WebGL in WebKitGTK under xvfb on CI: 24-bit screen suffices; renderer string masked | webgl,webkit,xvfb,tauri,ci,plotly,e2e | 2026-12-04 | 2.8/T2 | CAS-744 2db71fe8
C0190 | Which cas commands yield each 2D graphic item kind (app e2e fixtures) | app,e2e,plot,graphics,fixture,plotly | 2026-12-04 | 2.8/T3 | CAS-745 663dfe10
C0191 | Which cas commands yield cells, arc and filled polygons (app region fixtures) | app,e2e,plot,graphics,fixture,cells,arc | 2026-12-04 | 2.8/T4 | CAS-746 T4.c1
C0192 | Debounced cas/plot re-sampling of a Plotly zoom: controller apart, echo ignored, seam zoom | app,plotly,debounce,resample,vitest,e2e,webdriver | 2026-12-04 | 2.8/T5 | CAS-747 7da75fea
C0193 | Plotly 3D in the app: cone arrowheads, quaternion camera, live camera via seam | app,plotly,3d,cone,camera,quaternion,e2e,webdriver | 2026-12-04 | 2.8/T6 | CAS-748 0c5d702a
C0194 | Plotly toImage: round a fractional _fullLayout size before export | plotly,export,png,app,e2e | 2026-12-04 | 2.8/T7 | CI 47326856354 IHDR 727 vs 727.21875
C0195 | A new head in markup's giac tree reaches three printers: engine and mathml/convert | markup,mathml,latex,printer,lowering,cas-lang | 2026-12-04 | 2.8/T8 | T8.c1 CAS-717
C0196 | A binding construct in a rule's head leaves Mode::Parameters (lambda, block) | cas-lang,lowering,rules,proptest,symbols | 2026-12-04 | 2.8/T10 | CI 47355365410 props.rs, CAS-751
C0197 | Polynomial power: a size bound is no time bound; bound the last squaring's work | fuzz,timeout,limits,polynomial,power,karatsuba,cas-core | 2026-12-04 | 2.8/T10 | Fuzz 47360715108 rewrite, T10.c2 9ee57804 CAS-753
C0198 | Inverse iteration: start from the shifted inverse's largest column, not a fixed vector | eigenvectors,inverse-iteration,schur,balls,krawczyk,fuzz,cas-core | 2026-12-04 | 2.8/T10 | Fuzz 47360715108 decompositions_three, T10.c1 226a6316 CAS-752
C0199 | Plot window: weight adaptive samples by interval share before taking percentiles | plot,window,percentile,pole,adaptive,range | 2026-12-04 | 2.8/T13 | T13.c2 ac40e625 CAS-755
C0200 | Ball power: refuse by the bound on the result's binary exponent | fuzz,ball,power,limits,guard,cas-core,timeout | 2026-12-04 | 2.9/T1 | T1.c1 1ffb1ac8 CAS-719
C0201 | giac plot sweeps: evaluation error near 12-digit ties, jump tests by step, domain-edge samples | giac,plot,oracle,sweep,proptest,tolerance,f64 | 2026-12-05 | 2.9/T3 | T3.c1 4f499ab4 CAS-764
C0202 | Editing a large Lific page from the CLI: fetch, backup, write, diff | lific,page,cli,docs | 2026-12-05 | 2.9/T4 | T4.c1 CAS-DOC-63 §10 edit
C0203 | Headless Neovim corpus check: per-uri diagnostics wait, exit-aware waits, counts as evidence | neovim,lsp,headless,ci,corpus,diagnostics | 2026-12-05 | 2.9/T5 | T5.c1 d1d95b11, 3b8dddbc, CI 47480200830
C0204 | Plotly 2D axis traps: linecolor turns showline on, automargin titles, coloured axis as zeroline | plotly,app,axis,layout,3d,hover,e2e | 2026-12-05 | 2.9/T7 | CAS-758 ef905de1
C0205 | App e2e: many runs in one session (stale wait) and shots of exported files via img overlay | app,e2e,webdriver,screenshot,export,corpus | 2026-12-05 | 2.9/T8 | CI 47498238249, 36aac187 CAS-768 CAS-761
C0206 | Reviewing many app screenshots: paired contact sheets with montage | app,screenshot,review,imagemagick,e2e | 2026-12-05 | 2.9/T11 | CI 47522292744 app-e2e
