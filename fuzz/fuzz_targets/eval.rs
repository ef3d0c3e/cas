//! The cas-core evaluator on random expressions, under random rules,
//! attributes, defaults and assumptions, with small limits (CAS-60,
//! CAS-DOC-4 §10). Evaluation never panics, overflows the stack (each
//! input runs on a thread with just the stack its recursion limit allows)
//! or runs past its time budget; a result evaluates to itself; a trace at the
//! Verbose level changes no result, describes a consistent tree, and its
//! steps replayed from the input give the result; verification and the
//! warnings' messages never panic.
//!
//! The time budget follows from the limits only if rules cannot branch:
//! `f[x_] := f[g[x]] + f[h[x]]` makes `2^depth` distinct calls, and the
//! evaluator has no budget per call (CAS-DOC-4 R8). So a right-hand side
//! applies a user head at most once and passes none as an argument, and
//! has none of the natives that apply something to each part (`Map`,
//! `Apply`, `ReplaceAll`, `Function`, `Table`, and `Unapply`, which makes
//! one); the expression evaluated may. It
//! uses each pattern variable at most once, and a rule on a `Flat` head
//! has no tests or conditions (see [`pattern`]).
#![no_main]

use arbitrary::{Result, Unstructured};
use cas_core::{
    Attributes, Context, Domain, EvalError, EvalOptions, Expr, Integer, Limits, STACK_PER_LEVEL,
    Step, StepKind, Symbol, Trace, TraceLevel,
};
use libfuzzer_sys::fuzz_target;

/// The heads rules are defined on.
const HEADS: [&str; 4] = ["f", "g", "h", "k"];

/// Atoms besides numbers.
const ATOMS: [&str; 12] = [
    "a", "b", "c", "x", "y", "u", "I", "Pi", "E", "Infinity", "True", "False",
];

/// Builtins anywhere.
const BUILTINS: [&str; 895] = [
    "Plus",
    "Times",
    "Power",
    "List",
    "Sequence",
    "Hold",
    "And",
    "Or",
    "Not",
    "If",
    "Piecewise",
    "Greater",
    "Less",
    "Equal",
    "SameQ",
    "Length",
    "Part",
    "Abs",
    "Element",
    "Positive",
    "ElementwiseTimes",
    "Sqrt",
    "Surd",
    "DirectedInfinity",
    "IntegerQ",
    "FreeQ",
    "D",
    // What the language lowers to (CAS-123).
    "At",
    "ReplaceAt",
    "Range",
    "FiniteSet",
    "Factorial",
    "Equation",
    "ElementwiseDivide",
    "ElementwisePower",
    // Balls (CAS-83), decimal literals and `exact` (CAS-148).
    "Ball",
    "Decimal",
    "Exact",
    // `N` and the elementary functions of balls (CAS-84); `N`'s precision
    // stays within the limit on numbers.
    "N",
    "Exp",
    "Log",
    "Sin",
    "Cos",
    "ArcSin",
    "ArcTan",
    // The polynomial builtins (CAS-140, CAS-156), within a small limit on
    // terms.
    "Expand",
    "Together",
    "GCD",
    "HeuristicGCD",
    "ModularGCD",
    "SubresultantGCD",
    "EZGCD",
    "LCM",
    "PolynomialQuotient",
    "PolynomialRemainder",
    "PolynomialQuotientRemainder",
    "Exponent",
    "Coefficient",
    "LeadingCoefficient",
    "Numerator",
    "Denominator",
    "Content",
    "IntegerContent",
    "PrimitivePart",
    "Resultant",
    "Discriminant",
    // Factoring (CAS-185, CAS-187), its searches within the limit on terms.
    "Factor",
    "FactorRational",
    "FactorList",
    "FactorSquareFree",
    // Gröbner bases (CAS-288), elimination (CAS-292) and CAS-541.
    "GroebnerBasis",
    "GroebnerReduce",
    "Eliminate",
    "IdealMemberQ",
    "Syzygies",
    "GroebnerVariables",
    // Statistics (CAS-294).
    "Mean",
    "PopulationVariance",
    "PopulationStandardDeviation",
    "StandardDeviation",
    "Median",
    "Quantile",
    "Quartiles",
    "FirstQuartile",
    "ThirdQuartile",
    "PopulationCovariance",
    "Correlation",
    "LinearRegression",
    "PolynomialRegression",
    "ExponentialRegression",
    "LogarithmicRegression",
    "PowerRegression",
    // Discrete distributions (CAS-301).
    "BinomialCDF",
    "BinomialICDF",
    "PoissonPDF",
    "PoissonCDF",
    "PoissonICDF",
    "GeometricPDF",
    "GeometricCDF",
    "GeometricICDF",
    "NegativeBinomialPDF",
    "NegativeBinomialCDF",
    "NegativeBinomialICDF",
    "InverseErf",
    "NormalPDF",
    "NormalCDF",
    "NormalICDF",
    "ExponentialPDF",
    "ExponentialCDF",
    "ExponentialICDF",
    "UniformPDF",
    "UniformCDF",
    "UniformICDF",
    "StudentTPDF",
    "StudentTCDF",
    "StudentTICDF",
    "ChiSquarePDF",
    "ChiSquareCDF",
    "ChiSquareICDF",
    "FisherPDF",
    "FisherCDF",
    "FisherICDF",
    // Integrals (CAS-194), series and limits (CAS-203, CAS-205), and
    // equations (CAS-210, CAS-214).
    "Integrate",
    "Risch",
    "Series",
    "Limit",
    "Solve",
    "CSolve",
    "FSolve",
    "CFSolve",
    "Newton",
    "NSolve",
    // Differential equations (CAS-259).
    "DSolve",
    "KovacicSols",
    // Laplace transforms (CAS-274).
    "LaplaceTransform",
    "InverseLaplaceTransform",
    // Fourier transforms (CAS-DOC-41).
    "FourierTransform",
    "InverseFourierTransform",
    "UnitBox",
    "Sinc",
    "UnitTriangle",
    "Boxcar",
    "Hilbert",
    // Integer matrices (CAS-DOC-42).
    "HermiteDecomposition",
    "SmithDecomposition",
    "LatticeReduce",
    // Modular arithmetic (CAS-DOC-43).
    "Modular",
    // Permutations (CAS-DOC-45).
    "PermutationQ",
    "PermutationCycles",
    "CyclesPermutation",
    "CyclePermutation",
    "InversePermutation",
    "InverseCycle",
    "PermutationProduct",
    "PermutationCycleProduct",
    "CyclePermutationProduct",
    "CycleProduct",
    "PermutationOrder",
    "PermutationSignature",
    "PermutationMatrix",
    "NextPermutation",
    "PreviousPermutation",
    "PermutationGroup",
    "BitAnd",
    "BitOr",
    "BitXor",
    "HammingDistance",
    "Convert",
    "FactorialPower",
    "DiscreteFourierTransform",
    "InverseDiscreteFourierTransform",
    "Convolution",
    // The incomplete gamma function (CAS-DOC-46).
    "LowerGamma",
    // Matrix decompositions II (CAS-DOC-47).
    "HessenbergDecomposition",
    "CompanionMatrix",
    "SylvesterMatrix",
    "HadamardProduct",
    "LDLDecomposition",
    "PositiveDefiniteQ",
    "Inertia",
    "MatrixNorm",
    "L1Norm",
    "LInfinityNorm",
    "MaxNorm",
    "ConditionNumber",
    "GramSchmidt",
    "SingularValues",
    "ConjugateGradient",
    // Polynomial tools II (CAS-DOC-48).
    "PolynomialRoots",
    "FromRoots",
    "HornerEval",
    "TaylorShift",
    "RootMultiplicities",
    "PolynomialExtendedGCD",
    "PolynomialBezout",
    "PolynomialChineseRemainder",
    "SeriesDivision",
    "PadeApproximant",
    "ComplexFactor",
    "CompleteSquare",
    "DigitPolynomial",
    "BerlekampMassey",
    // Polynomial tools III (CAS-540, CAS-543).
    "RootOf",
    "FactoredFromRoots",
    "Homogenize",
    "TotalDegree",
    "FactorXn",
    "BezoutMatrix",
    "IrreduciblePolynomialQ",
    // Statistics II (CAS-DOC-50).
    "Frequencies",
    "CumulatedFrequencies",
    "Classes",
    "CovarianceCorrelation",
    "RootMeanSquare",
    "MovingAverage",
    // Hypothesis tests (CAS-DOC-52).
    "ZTest",
    "TTest",
    "ChiSquareTest",
    "KolmogorovCDF",
    "KolmogorovSmirnovTest",
    "WilcoxonDistribution",
    "WilcoxonStatistic",
    "WilcoxonTest",
    "GammaPDF",
    "GammaCDF",
    "GammaICDF",
    "BetaPDF",
    "BetaCDF",
    "BetaICDF",
    "WeibullPDF",
    "WeibullCDF",
    "WeibullICDF",
    "CauchyPDF",
    "CauchyCDF",
    "CauchyICDF",
    "ZTransform",
    "InverseZTransform",
    "KroneckerDelta",
    "RSolve",
    "SeqSolve",
    "Residue",
    "FourierCosCoefficient",
    "FourierSinCoefficient",
    "FourierCoefficient",
    "NIntegrate",
    "Area",
    "InterpolatingPolynomial",
    "Spline",
    "ThieleInterpolation",
    "LinSpace",
    "LinearInterpolate",
    "IntervalToCenter",
    "CenterToInterval",
    "RationalInterpolation",
    "TrigonometricInterpolation",
    "NumericalDerivative",
    "NDeriv",
    "BSpline",
    "SplineFit",
    "PolynomialFit",
    "MinimaxApproximation",
    "LegendreP",
    "HermiteH",
    "LaguerreL",
    "ChebyshevT",
    "ChebyshevU",
    "MakeList",
    "Sort",
    "Reverse",
    "Rotate",
    "Join",
    "Append",
    "Prepend",
    "First",
    "Rest",
    "Flatten",
    "Dimensions",
    "Select",
    "Reject",
    "Count",
    "MemberIndex",
    "Zip",
    "Accumulate",
    "FindPositions",
    "FirstPosition",
    "CountEqual",
    "CountLess",
    "CountGreater",
    "Differences",
    "AccumulateHeadTail",
    "Lengths",
    "MakeVector",
    "MakeSequence",
    "NewList",
    "Enumerate",
    "Copy",
    "ApplyEach",
    "FoldLeft",
    "FoldRight",
    "Multiply",
    "InsertAt",
    "SubstituteOperands",
    "Heapify",
    "HeapPush",
    "HeapPop",
    "PowerExpand",
    "CommonDenominator",
    "RawNumerator",
    "RawDenominator",
    "CancelPair",
    "Regroup",
    "SumOfSquares",
    "LogB",
    "Log2",
    "Log10",
    "Exp10",
    "Radians",
    "Degrees",
    "Normalize",
    "AlgebraicSubstitute",
    "Identifiers",
    "Kernels",
    "AlgebraicVariables",
    "Reorder",
    "Evaluate",
    "EvaluateBoolean",
    "EpsilonToZero",
    "InfiniteQ",
    "IndeterminateQ",
    "Compare",
    "EquationToDifference",
    "EquationToList",
    "ListToEquations",
    "EquationsToList",
    "Apart",
    "ComplexApart",
    "ProperFraction",
    "NumeratorDenominator",
    "CoefficientList",
    "FromCoefficients",
    "TrailingCoefficient",
    "Valuation",
    "CountRoots",
    "RealRoots",
    "RealRootIsolation",
    "PositiveRootIsolation",
    "PositiveRootUpperBound",
    "PositiveRootLowerBound",
    "SturmSequence",
    "RationalRoots",
    "ComplexRationalRoots",
    "ComplexRoots",
    "LUDecomposition",
    "QRDecomposition",
    "CholeskyDecomposition",
    "JordanDecomposition",
    "MinimalPolynomial",
    "MatrixExp",
    "MatrixPower",
    "DiagonalMatrix",
    "HilbertMatrix",
    "VandermondeMatrix",
    "Norm",
    "FrobeniusNorm",
    // Number theory (CAS-267 to CAS-271).
    "PrimeQ",
    "NextPrime",
    "PreviousPrime",
    "IntegerFactor",
    "IntegerFactorList",
    "EcmFactor",
    "Divisors",
    "EulerPhi",
    "PowerMod",
    "ExtendedGCD",
    "ChineseRemainder",
    "JacobiSymbol",
    "LegendreSymbol",
    "BernoulliB",
    "Prime",
    "PrimePi",
    "ChineseRemainderLists",
    "ListGCD",
    "FractionMod",
    "IntegerCompositions",
    "BernoulliMod",
    "IsPrime",
    // Linear algebra (CAS-218 to CAS-222).
    "Transpose",
    "IdentityMatrix",
    "Tr",
    "Dot",
    "Cross",
    "Det",
    "Inverse",
    "RowReduce",
    "MatrixRank",
    "NullSpace",
    "ColumnSpace",
    "LinSolve",
    "CharacteristicPolynomial",
    "Eigenvalues",
    "Eigenvectors",
    "Matrix",
    "MakeMatrix",
    "ListToMatrix",
    "MatrixToList",
    "BlockMatrix",
    "JordanBlock",
    "BlockDiagonalMatrix",
    "RowDimension",
    "ColumnDimension",
    "MatrixRow",
    "MatrixColumn",
    "SubMatrix",
    "DeleteRows",
    "DeleteColumns",
    "MultiplyRow",
    "MultiplyRowAdd",
    "ScaleRowAdd",
    "ScaleRow",
    "RowAdd",
    "RowSwap",
    "ColumnSwap",
    "RowSpace",
    "ColSpace",
    "IntersectionBasis",
    "SystemMatrix",
    "Redimension",
    "Border",
    "SemiAugment",
    "Simultaneous",
    "NewMatrix",
    "UpperTriangle",
    "LowerTriangle",
    "MatrixToQuadratic",
    "QuadraticToMatrix",
    "ChangeBasis",
    "ConjugateTranspose",
    "Basis",
    "FillValue",
    "NthRoot",
    "ArcTan2",
    "Has",
    "FloorMod",
    "FractionalIntegerParts",
    "MultinomialProbability",
    "ModularOrder",
    "SignedFactorList",
    "AverageRateOfChange",
    "BoxConstraints",
    "AddTable",
    "Period",
    "AbsLinearize",
    "ExpLinearize",
    "ShiftPhase",
    "NonRecursiveTogether",
    "Envelope",
    "LastElement",
    "ArithmeticRange",
    "ShiftList",
    "DeleteAt",
    "ElementAt",
    "Divide",
    "GetType",
    "FormatNumber",
    "DayOfWeek",
    "RootsWithMultiplicity",
    "TruncateDegree",
    "PolynomialDivisors",
    "RandomChoice",
    "DetMinor",
    "AdjointMatrix",
    "RowEchelon",
    "Pivot",
    "JordanMatrix",
    "GaussSquares",
    "RationalJordanForm",
    // Sums and products (CAS-224, CAS-225).
    "Sum",
    "Product",
    "Binomial",
    // Simplification (CAS-229, CAS-233).
    "Simplify",
    "TrigExpand",
    "TrigReduce",
    "TrigToExp",
    "ExpToTrig",
    // Hyperbolic functions (CAS-238).
    "Sinh",
    "Cosh",
    "Tanh",
    "ArcSinh",
    "ArcCosh",
    "ArcTanh",
    // Reciprocal trigonometric functions (CAS-239).
    "Sec",
    "Csc",
    "Cot",
    "ArcSec",
    "ArcCsc",
    "ArcCot",
    // Complex parts (CAS-240).
    "Re",
    "Im",
    "Conjugate",
    "Arg",
    // Rounding, sign and order (CAS-241).
    "Floor",
    "Ceiling",
    "Round",
    "Sign",
    "Max",
    "Min",
    // Special functions (CAS-243).
    "Gamma",
    "Beta",
    "Zeta",
    "Erf",
    "Erfc",
    // The exponential, sine, cosine and logarithmic integrals (CAS-354).
    "ExpIntegralEi",
    "SinIntegral",
    "CosIntegral",
    "LogIntegral",
    // The polygamma functions and Euler's constant (CAS-355).
    "PolyGamma",
    "EulerGamma",
    // Lambert's W (CAS-356).
    "LambertW",
    // Set operations (CAS-365).
    "Union",
    "Intersection",
    "Complement",
    "IncludedQ",
    // The step and the delta (CAS-273).
    "HeavisideTheta",
    "DiracDelta",
    // The Bessel and Airy functions (CAS-382).
    "BesselJ",
    "BesselY",
    "BesselI",
    "BesselK",
    "AiryAi",
    "AiryBi",
    "AiryAiPrime",
    "AiryBiPrime",
    // Exponentials, powers and logarithms rewritten (CAS-396).
    "HyperbolicToExp",
    "ExpToPower",
    "PowerToExp",
    "ExpExpand",
    "LogExpand",
    "LogCombine",
    // Trigonometric substitutions (CAS-397).
    "HalfTan",
    "HalfTanHyperbolicToExp",
    "TanToSinCos",
    "SinToCosTan",
    "CosToSinTan",
    "TanToSinCos2",
    "TanToCosSin2",
    // Pythagorean forms (CAS-398).
    "TrigToCos",
    "TrigToSin",
    "TrigToTan",
    // giac's `tcollect` (CAS-399).
    "TrigCollect",
    // Inverse trigonometric functions (CAS-400).
    "ArcCosToArcSin",
    "ArcSinToArcCos",
    "ArcCosToArcTan",
    "ArcSinToArcTan",
    "ArcTanToArcCos",
    "ArcTanToArcSin",
    "ArcTrigToLog",
    // Complex parts (CAS-401).
    "ComplexExpand",
    "MultiplyConjugate",
    "MultiplyComplexConjugate",
    // Combinations and the Heaviside forms (CAS-402).
    "Combine",
    "TranscendentalSimplify",
    "SignToHeaviside",
    "HeavisideToSign",
    "LinearStep",
    "SimplifyDirac",
    "Periodic",
    "IntegrateByPartsDV",
    "IntegrateByPartsU",
    "Preval",
    "FunctionDiff",
    "Revert",
    "SumRiemann",
    "WZCertificate",
    "EulerLagrange",
    "JacobiEquation",
    "ConjugateEquation",
    "FunctionDomain",
    "Convex",
    "TabVar",
    "TabSign",
    // Vector calculus (CAS-408).
    "Grad",
    "Divergence",
    "Curl",
    "Laplacian",
    "Hessian",
    // Potentials (CAS-409).
    "Potential",
    "VectorPotential",
    // Curves (CAS-410).
    "Curvature",
    "Frenet",
    "Evolute",
    "ArcLength",
    // Implicit differentiation (CAS-412).
    "ImplicitD",
    // Optimization (CAS-415).
    "Extrema",
    "Minimize",
    "Maximize",
    "FMin",
    "FMax",
    "LPSolve",
    "NLPSolve",
    "TPSolve",
    "SimplexReduce",
    "FindMinimum",
    "FrankWolfe",
    "SimulatedAnnealing",
    "BVPSolve",
    "BartlettHannWindow",
    "BlackmanHarrisWindow",
    "BlackmanWindow",
    "BohmanWindow",
    "CosineWindow",
    "GaussianWindow",
    "HammingWindow",
    "HannPoissonWindow",
    "HannWindow",
    "ParzenWindow",
    "PoissonWindow",
    "RiemannWindow",
    "TriangleWindow",
    "TukeyWindow",
    "WelchWindow",
    "LowPass",
    "HighPass",
    "CrossCorrelation",
    "AutoCorrelation",
    "Threshold",
    // Number theory II (CAS-422).
    "QuotientRemainder",
    "SymmetricMod",
    "PseudoprimeQ",
    "Cyclotomic",
    "MultiplicativeOrder",
    "PrimitiveRoot",
    "ContinuedFraction",
    "FromContinuedFraction",
    "IntegerSolveLinear",
    "PrimeSumOfSquares",
    "IntegerSolve",
    // Settings (CAS-545).
    "AllTrigSolutions",
    "WithSqrt",
    "ApproxMode",
    "ComplexMode",
    "ComplexVariables",
    "AngleRadian",
    "KeepAlgext",
    "IncreasingPower",
    "Epsilon",
    "EvalLevel",
    "AutoSimplify",
    "CasSetup",
    "RurCertify",
    "GbasisMaxPairs",
    "GbasisSimultPrimes",
    "Restart",
    "RemoveAllVariables",
    "RemoveAToZ",
    "Variables",
    "Ans",
    "Quest",
    "Time",
    "Monotonic",
    "Version",
    "NoDisplay",
    // Strings (CAS-611, CAS-613).
    "Char",
    "Asc",
    "Ord",
    "InString",
    "Contains",
    "Mid",
    "Left",
    "Right",
    "Levenshtein",
    "Hamming",
    // Strings (CAS-612).
    "Split",
    "StringJoin",
    "Trim",
    "Strip",
    // Expressions as text and back (CAS-614).
    "ToString",
    "ToExpression",
    "Cat",
    "LaTeX",
    "ExportMathML",
    "MathML",
    // Types, integer parts and truncation (CAS-621, CAS-622).
    "Type",
    "DomFloat",
    "DomInt",
    "DomRat",
    "DomComplex",
    "DomIdent",
    "DomList",
    "DomSymbolic",
    "DomString",
    "DomFunc",
    "IntegerPart",
    "FractionalPart",
    "Truncate",
    // Sorting (CAS-622).
    "SortAscending",
    "SortDescending",
    "SortPermutation",
    // Symbols and least squares (CAS-623).
    "MakeSymbol",
    "SymbolArray",
    "LeastSquares",
    "LQDecomposition",
    "AscendingSingularValueDecomposition",
    // Random variables (CAS-624).
    "RandomVariable",
    "RandomMultinomial",
    // Upper tails and the functions of a law by its name (CAS-625, CAS-626).
    "UpperTailNormal",
    "UpperTailStudent",
    "UpperTailChiSquare",
    "UpperTailFisher",
    "CDF",
    "InverseCDF",
    "MomentGeneratingFunction",
    // The logistic and its regression (CAS-627).
    "Logistic",
    "LogisticRegression",
    // Markov chains (CAS-628).
    "MarkovChain",
    "RandomMarkovChain",
    // Density estimation and fitting (CAS-629).
    "KernelDensity",
    "Bandwidth",
    "Bins",
    "FitDistribution",
    // Clustering (CAS-630).
    "KMeans",
    "Cluster",
    // Sound clips (CAS-631).
    "SoundClip",
    "CreateWav",
    "SoundSeconds",
    "SampleRate",
    "BitDepth",
    "Channels",
    "Duration",
    "ChannelData",
    "About",
    // Clip edits (CAS-632).
    "SetChannelData",
    "Stereo2Mono",
    "Mixdown",
    "Splice",
    // Resampling (CAS-633).
    "Resample",
    "DiscreteWaveletTransform",
    "InverseDiscreteWaveletTransform",
    // Analytic signals (CAS-635).
    "InstantaneousFrequency",
    "InstantaneousPhase",
    "EmpiricalModeDecomposition",
    // Short-time Fourier and Hilbert-Huang transforms (CAS-648).
    "ShortTimeFourierTransform",
    "InverseShortTimeFourierTransform",
    "HilbertHuangTransform",
    // Function plots (CAS-721).
    "Plot",
    "PlotFunc",
    "DrawInv",
    "XStep",
    "NStep",
    "GlX",
    "GlY",
    "GlZ",
    // Parametric and polar curves, Bézier curves, point lists (CAS-722).
    "PlotParam",
    "PlotPolar",
    "PlotList",
    "Bezier",
    "TStep",
    // Lines, papers and recurrence plots (CAS-722).
    "PlotSeq",
    "Line",
    "LineHorz",
    "LineVert",
    "DotPaper",
    "GridPaper",
    "LinePaper",
    "TrianglePaper",
    "PlotWav",
    "PlotSpectrum",
    "PlotImplicit",
    "PlotInequation",
    "ImfPlot",
    "PlotArea",
    "PlotContour",
    "Plot3D",
    "PlotDensity",
    "PlotField",
    "PlotOde",
    "PlotProba",
    "Histogram",
    "BarPlot",
    "Pie",
    "BoxWhisker",
    "ScatterPlot",
    "PolygonPlot",
    "PolygonScatterPlot",
    "Batons",
    "PlotCdf",
    "LinearRegressionPlot",
    "ExponentialRegressionPlot",
    "LogarithmicRegressionPlot",
    "PowerRegressionPlot",
    "PolynomialRegressionPlot",
    "LogisticRegressionPlot",
    "Axes",
    // Plot options (CAS-723).
    "Black",
    "White",
    "Red",
    "Green",
    "Blue",
    "Yellow",
    "Magenta",
    "Cyan",
    "Orange",
    "Purple",
    "Pink",
    "Grey",
    "Brown",
    "Olive",
    "Teal",
    "Navy",
    "Gold",
    "Violet",
    "LineWidth1",
    "LineWidth2",
    "LineWidth3",
    "LineWidth4",
    "LineWidth5",
    "LineWidth6",
    "LineWidth7",
    "PointWidth1",
    "PointWidth2",
    "PointWidth3",
    "PointWidth4",
    "PointWidth5",
    "PointWidth6",
    "PointWidth7",
    "SolidLine",
    "DashLine",
    "DashDotLine",
    "DashDotDotLine",
    "CapFlatLine",
    "CapRoundLine",
    "CapSquareLine",
    "RhombusPoint",
    "PlusPoint",
    "InvisiblePoint",
    "SquarePoint",
    "CrossPoint",
    "TrianglePoint",
    "StarPoint",
    "PointPoint",
    "Filled",
    "Filled1",
    "Filled2",
    "Filled3",
    "Filled4",
    "Filled5",
    "Filled6",
    "Quadrant1",
    "Quadrant2",
    "Quadrant3",
    "Quadrant4",
    "HiddenName",
    "Display",
    "Color",
    "Legend",
    "Thickness",
    "Style",
    "Title",
    "Labels",
    "GlOrtho",
    "GlXtick",
    "GlYtick",
    "GlShownames",
    "GlShowaxes",
    "GlXAxisUnit",
    "GlYAxisUnit",
    "GlXAxisColor",
    "GlYAxisColor",
    "GlXAxisName",
    "GlYAxisName",
    "GlZtick",
    "GlZAxisUnit",
    "GlZAxisColor",
    "GlZAxisName",
    "GlQuaternion",
    "GlTexture",
    "YStep",
    "ZStep",
    "UStep",
    "VStep",
    "Unfactored",
    // Colours and small 2D commands (CAS-723).
    "Rgb",
    "Hsv",
    "Rgb2Hsv",
    "Hsv2Rgb",
    "Rgb2Xyz",
    "Xyz2Rgb",
    "Colormap",
    "Axis",
    "Ox2dUnitVector",
    "Oy2dUnitVector",
    "Frame2d",
    // 3D frames (CAS-738).
    "Frame3d",
    "Ox3dUnitVector",
    "Oy3dUnitVector",
    "Oz3dUnitVector",
];

/// Builtins that apply something to parts, only in the expression
/// evaluated: `Table` among them, which evaluates its held body at each
/// value of its index (CAS-370), and `Unapply`, which makes a `Function`.
/// Not `ReplaceRepeated`: a rule that matches what it makes, such as an
/// integer becoming `-3 + y`, grows the expression at each of its rounds.
const APPLYING: [&str; 6] = ["Map", "Apply", "ReplaceAll", "MatchQ", "Unapply", "Table"];

/// The names pattern variables take.
const VARIABLES: [&str; 3] = ["n", "m", "s"];

/// What a thread of its own keeps besides its levels, as cas-core's
/// `STACK_RESERVE`.
const RESERVE: usize = 256 << 10;

fn sym(name: &str) -> Expr {
    Symbol::new(name).into()
}

fn apply(head: &str, args: &[Expr]) -> Expr {
    Expr::apply(&sym(head), args)
}

/// A number, an atom, or a pattern variable when `room` has one.
fn leaf(u: &mut Unstructured<'_>, room: &mut Room) -> Result<Expr> {
    Ok(match u.int_in_range(0u8..=9)? {
        0..=3 => Expr::from(i64::from(u.int_in_range(-3i8..=9)?)),
        4 => Expr::parse_full_form(*u.choose(&[
            "1/2",
            "-3/4",
            "Complex[1, 2]",
            "2/3",
            // Balls (CAS-83): 0.1 at 53 bits, an exact 2.0, an inexact
            // ball around 0, a complex ball.
            "Ball[0x1.999999999999ap-4, 0x1p-57]",
            "Ball[0x1p+1, 0x0p+0]",
            "Ball[0x0p+0, 0x1p-50]",
            "Complex[Ball[0x1p-1, 0x1p-60], Ball[0x1p+0, 0x0p+0]]",
        ])?)
        .expect("a number"),
        5 if room.variables => {
            let i = u.choose_index(VARIABLES.len())?;
            match &mut room.used {
                Some(used) if used[i] => sym(u.choose(&ATOMS)?),
                Some(used) => {
                    used[i] = true;
                    sym(VARIABLES[i])
                }
                None => sym(VARIABLES[i]),
            }
        }
        _ => sym(u.choose(&ATOMS)?),
    })
}

/// What an expression may contain: the calls to user heads left (none
/// once spent; `None` for any number), whether natives that apply to
/// parts are allowed, whether pattern variables appear as atoms, and, in
/// a right-hand side, those used: each at most once, since `k[n___] :=
/// k[n, n, n]` triples its arguments at each rewrite.
#[derive(Clone, Copy)]
struct Room {
    calls: Option<u8>,
    applying: bool,
    variables: bool,
    used: Option<[bool; VARIABLES.len()]>,
}

/// No calls, no natives that apply to parts, variables as often as wanted:
/// the tests of conditions.
const TESTS: Room = Room {
    calls: Some(0),
    applying: false,
    variables: true,
    used: None,
};

fn expr(u: &mut Unstructured<'_>, depth: u8, room: &mut Room) -> Result<Expr> {
    if depth == 0 || u.ratio(1, 3)? {
        return leaf(u, room);
    }
    let count = u.int_in_range(0u8..=3)?;
    let args = |u: &mut Unstructured<'_>, room: &mut Room| -> Result<Vec<Expr>> {
        (0..count).map(|_| expr(u, depth - 1, room)).collect()
    };
    Ok(match u.int_in_range(0u8..=11)? {
        0..=5 => {
            let head = *u.choose(&BUILTINS)?;
            apply(head, &args(u, room)?)
        }
        6 | 7 if room.calls != Some(0) => {
            room.calls = room.calls.map(|c| c - 1);
            let head = *u.choose(&HEADS)?;
            apply(head, &args(u, room)?)
        }
        // A sub-rule's subject, `s[…][…]`.
        8 if room.calls != Some(0) => {
            room.calls = room.calls.map(|c| c - 1);
            let inner = Expr::apply(&sym("s"), &args(u, room)?);
            Expr::apply(&inner, &[expr(u, depth - 1, room)?])
        }
        9 if room.applying => {
            let head = *u.choose(&APPLYING)?;
            let subject = expr(u, depth - 1, room)?;
            if head == "Table" {
                // The body at a few values of an index.
                let index = sym(u.choose(&["x", "y", "u"])?);
                let from = Expr::from(i64::from(u.int_in_range(-2i8..=2)?));
                let to = Expr::from(i64::from(u.int_in_range(-2i8..=3)?));
                return Ok(apply(head, &[subject, index, from, to]));
            }
            let second = match head {
                "Map" | "Apply" => sym(u.choose(&HEADS)?),
                "MatchQ" => pattern(u, depth - 1, true)?,
                "Unapply" => sym(u.choose(&ATOMS)?),
                _ => apply(
                    "Rule",
                    &[pattern(u, depth - 1, true)?, expr(u, depth - 1, room)?],
                ),
            };
            match head {
                "Map" | "Apply" => apply(head, &[second, subject]),
                _ => apply(head, &[subject, second]),
            }
        }
        10 if room.applying => {
            let body = expr(u, depth - 1, room)?;
            let function = if u.ratio(1, 3)? {
                apply("Unapply", &[body, sym(u.choose(&["x", "y", "u"])?)])
            } else {
                apply("Function", &[sym("n"), body])
            };
            Expr::apply(&function, &args(u, room)?)
        }
        // A number applied as a function, which warns.
        11 if u.ratio(1, 4)? => {
            let number = Expr::from(i64::from(u.int_in_range(-3i8..=9)?));
            Expr::apply(&number, &args(u, room)?)
        }
        _ => apply("List", &args(u, room)?),
    })
}

/// A pattern: blanks, named or with a head, sequences, defaults,
/// alternatives, a literal, and with `tests` tests and conditions without
/// calls. Not under a `Flat` head: there a blank may bind a new group
/// `k[a, b]`, whose test evaluates it, which matches the rule again with a
/// budget of its own (R8), and so on.
fn pattern(u: &mut Unstructured<'_>, depth: u8, tests: bool) -> Result<Expr> {
    let blank = |u: &mut Unstructured<'_>| -> Result<Expr> {
        let kind = *u.choose(&["Blank", "BlankSequence", "BlankNullSequence"])?;
        Ok(if u.ratio(1, 3)? {
            // Heads of applications, and of kinds of atoms (CAS-150).
            let heads = [
                "List", "f", "Plus", "Integer", "Rational", "Real", "Complex", "Symbol",
            ];
            apply(kind, &[sym(u.choose(&heads)?)])
        } else {
            apply(kind, &[])
        })
    };
    let mut no_calls = TESTS;
    Ok(match u.int_in_range(0u8..=9)? {
        0..=3 => apply("Pattern", &[sym(u.choose(&VARIABLES)?), blank(u)?]),
        4 => blank(u)?,
        5 => apply(
            "Optional",
            &[apply(
                "Pattern",
                &[sym(u.choose(&VARIABLES)?), apply("Blank", &[])],
            )],
        ),
        6 if depth > 0 => apply(
            "Alternatives",
            &[pattern(u, depth - 1, tests)?, pattern(u, depth - 1, tests)?],
        ),
        7 if depth > 0 && tests => apply(
            "Condition",
            &[
                pattern(u, depth - 1, tests)?,
                expr(u, depth - 1, &mut no_calls)?,
            ],
        ),
        8 if tests => apply(
            "PatternTest",
            &[
                apply(
                    "Pattern",
                    &[sym(u.choose(&VARIABLES)?), apply("Blank", &[])],
                ),
                sym(u.choose(&["IntegerQ", "ListQ", "NumberQ"])?),
            ],
        ),
        _ => expr(u, depth.min(1), &mut no_calls)?,
    })
}

/// A context with random attributes, defaults, rules, domain and
/// assumptions, and small limits, `recursion` levels deep, evaluating on
/// the caller's thread.
fn context(u: &mut Unstructured<'_>, recursion: u32) -> Result<Context> {
    let mut ctx = Context::new();
    ctx.set_language(Some(cas_lang::Hook::english()));
    // First: definitions and assumptions evaluate too.
    let mut limits: Limits = ctx.limits();
    limits.recursion = recursion;
    limits.iterations = u.int_in_range(16..=128)?;
    limits.match_steps = u.int_in_range(1_000..=10_000)?;
    limits.number_bits = 1 << u.int_in_range(6u32..=14)?;
    limits.terms = 1 << u.int_in_range(4u32..=12)?;
    limits.stack = 0;
    ctx.set_limits(limits);
    let mut attributes = [Attributes::NONE; HEADS.len()];
    for a in &mut attributes {
        for one in [
            Attributes::FLAT,
            Attributes::ORDERLESS,
            Attributes::ONE_IDENTITY,
            Attributes::LISTABLE,
            Attributes::HOLD_ALL,
            Attributes::HOLD_FIRST,
            Attributes::HOLD_REST,
        ] {
            if u.ratio(1, 6)? {
                *a = a.union(one);
            }
        }
    }
    let flat = |head: &str| {
        matches!(head, "Plus" | "Times")
            || HEADS
                .iter()
                .zip(&attributes)
                .any(|(h, a)| *h == head && a.contains(Attributes::FLAT))
    };
    let set_attributes = |ctx: &mut Context| {
        for (head, a) in HEADS.iter().zip(attributes) {
            let _ = ctx.set_attributes(Symbol::new(head), a);
        }
    };
    // Attributes before the rules or after them, which recompiles them.
    let before = u.arbitrary::<bool>()?;
    if before {
        set_attributes(&mut ctx);
    }
    if u.ratio(1, 4)? {
        let _ = ctx.set_default(Symbol::new(u.choose(&HEADS)?), leaf(u, &mut { TESTS })?);
    }
    for _ in 0..u.int_in_range(0u8..=5)? {
        // A down-rule, a sub-rule `s[…][…]` or an up-rule.
        let kind = u.int_in_range(0u8..=4)?;
        let head = match kind {
            1 => "s",
            2 => *u.choose(&["g", "Plus", "Times", "Power", "Abs"])?,
            _ => *u.choose(&HEADS)?,
        };
        let tests = !flat(head);
        let count = u.int_in_range(0u8..=3)?;
        let mut args: Vec<Expr> = (0..count)
            .map(|_| pattern(u, 2, tests))
            .collect::<Result<_>>()?;
        let mut room = Room {
            calls: Some(1),
            applying: false,
            variables: true,
            used: Some([false; VARIABLES.len()]),
        };
        let rhs = expr(u, 3, &mut room)?;
        let rhs = if tests && u.ratio(1, 4)? {
            apply("Condition", &[rhs, expr(u, 2, &mut { TESTS })?])
        } else {
            rhs
        };
        let _ = match kind {
            0 => ctx.define(&apply(head, &args), &rhs),
            1 => {
                let inner = Expr::apply(&sym("s"), &args);
                let arg = pattern(u, 1, tests)?;
                ctx.define_delayed(&Expr::apply(&inner, &[arg]), &rhs)
            }
            2 => {
                let tag = *u.choose(&["a", "b", "u"])?;
                args.push(sym(tag));
                ctx.define_up_delayed(Symbol::new(tag), &apply(head, &args), &rhs)
            }
            _ => ctx.define_delayed(&apply(head, &args), &rhs),
        };
    }
    if !before {
        set_attributes(&mut ctx);
    }
    if u.ratio(1, 5)? {
        ctx.set_domain(Domain::Complex);
    }
    for _ in 0..u.int_in_range(0u8..=2)? {
        let assumption = match u.int_in_range(0u8..=4)? {
            0 => "Greater[x, 0]",
            1 => "Element[a, Integers]",
            2 => "Less[b, x]",
            3 => "Unequal[y, 0]",
            _ => "And[Positive[u], Greater[u, b]]",
        };
        ctx = ctx.assuming(Expr::parse_full_form(assumption).expect("an assumption"));
    }
    Ok(ctx)
}

/// Replays `steps`, located in `start`, checking each evaluation among
/// their children, as the trace tests do: the expression they make.
fn replay<'t>(trace: &'t Trace, start: &Expr, steps: impl Iterator<Item = &'t Step>) -> Expr {
    let mut e = start.clone();
    for s in steps {
        match s.kind {
            StepKind::Algorithm(_) => continue,
            StepKind::Evaluation => panic!("an evaluation located in {e:?}: {s:?}"),
            _ => {}
        }
        let part = e
            .part(&s.position)
            .unwrap_or_else(|| panic!("no part {s:?} in {e:?}"));
        assert_eq!(*part, s.before, "at {:?} in {e:?}", s.position);
        e = e
            .replace_part(&s.position, s.after.clone())
            .expect("the part exists");
        for c in trace.children(s) {
            if c.kind == StepKind::Evaluation {
                assert_eq!(replay(trace, &c.before, trace.children(c)), c.after);
            }
        }
    }
    e
}

/// The tree a trace describes: ids are places, parents and children agree.
fn check_tree(trace: &Trace) {
    for (i, s) in trace.steps.iter().enumerate() {
        assert_eq!(s.id, i);
        for &c in &s.children {
            assert!(
                c < i && trace.steps[c].parent == Some(i),
                "child {c} of {i}"
            );
        }
        if let StepKind::Memo { first: Some(f) } = s.kind {
            assert!(f < i, "memo {i} points at {f}");
        }
    }
}

fuzz_target!(|data: &[u8]| {
    let mut u = Unstructured::new(data);
    let Ok(recursion) = u.int_in_range(16u32..=128) else {
        return;
    };
    // A thread with just the stack the levels may take, so that a path
    // through a level larger than `STACK_PER_LEVEL` overflows it.
    let stack = RESERVE + recursion as usize * STACK_PER_LEVEL;
    std::thread::scope(|scope| {
        let thread = std::thread::Builder::new()
            .stack_size(stack)
            .spawn_scoped(scope, move || check(u, recursion))
            .expect("the thread starts");
        if let Err(panic) = thread.join() {
            std::panic::resume_unwind(panic);
        }
    });
});

/// The checks on one input.
fn check(mut u: Unstructured<'_>, recursion: u32) {
    let u = &mut u;
    let Ok(ctx) = context(u, recursion) else {
        return;
    };
    let mut room = Room {
        calls: None,
        applying: true,
        variables: false,
        used: None,
    };
    let Ok(e) = expr(u, 5, &mut room) else {
        return;
    };
    // Drawing natives advance the context's generator (CAS-628): each
    // evaluation compared starts from the same seed, so draws repeat.
    let seed = || ctx.seed_random(&Integer::from(0));
    seed();
    let plain = ctx.eval(&e);
    if let Ok(r) = &plain {
        seed();
        // A part that warned in its own rewrites is memoised for the call
        // only, never stamped (CAS-149's memoise_warned): re-evaluating `r`
        // in a new call pays its levels again and may pass the limit where
        // the first call took the memo hit. Without caches `e` stops there
        // too (T6.c3, fuzz run 45802274513), so a limit here is tolerated.
        let again = ctx.eval(r);
        if !matches!(
            again,
            Err(EvalError::RecursionLimit | EvalError::IterationLimit | EvalError::MatchLimit)
        ) {
            assert_eq!(again.as_ref(), Ok(r), "{e:?} gave {r:?}");
        }
    }
    seed();
    let (traced, report) = ctx.eval_with(
        &e,
        &EvalOptions {
            trace: TraceLevel::Verbose,
        },
    );
    // A first evaluation stopped by a limit leaves the fixpoint stamps of
    // the parts it finished on the context, so a second one may take fewer
    // levels and finish: then a third agrees with it.
    let limit = |r: &Result<Expr, EvalError>| {
        matches!(
            r,
            Err(EvalError::RecursionLimit | EvalError::IterationLimit | EvalError::MatchLimit)
        )
    };
    // The other way round, a stamp may take a second one more levels: a
    // native's first call of a part at a shallow level that finished as a
    // stamped fixpoint memoised the parts it evaluated (`D[1/x, x]` inside
    // `Integrate`), which the native met again deeper; the second takes
    // the stamp hit, memoises nothing, and evaluates them in full at the
    // deep level, past the limit. Without caches the input stops there too.
    let limited = limit(&plain);
    if limited && let Ok(t) = &traced {
        seed();
        assert_eq!(ctx.eval(&e).as_ref(), Ok(t), "{e:?} after a limit");
    } else if !(plain.is_ok() && limit(&traced)) {
        assert_eq!(
            traced.is_ok(),
            plain.is_ok(),
            "{e:?}: {traced:?} and {plain:?}"
        );
    }
    check_tree(&report.trace);
    if let (Ok(r), Ok(t)) = (&plain, &traced) {
        assert_eq!(t, r, "{e:?}");
        // A truncated trace is a prefix of the steps, not replayable.
        if !report.trace.truncated {
            assert_eq!(&replay(&report.trace, &e, report.trace.top()), r, "{e:?}");
        }
    }
    for w in &report.warnings {
        let _ = w.to_string();
    }
    if report.trace.steps.len() <= 64 {
        let _ = report.trace.verify(&ctx);
    }
}
