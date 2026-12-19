# Executable knowledge model

The model separates facts supplied by the contract from selected tests and observed behavior. An operation owns request and success object entities. Each object maps property names to typed constraints and records required membership, openness and an optional directed ordering relationship. Validation returns field/rule evidence. The empty field denotes an object-level violation.

## Four layers of evidence

1. **Facts** describe an operation, method, literal route, request schema and success schema. Properties have types, permitted values, presence conditions and optional relationships. These facts come from the contract and documented defaults.
2. **Inference rules** select operators using those facts, validate candidates against the entire object and map the resulting constraint violations to an expected HTTP status. The oracle has no fixture API.
3. **Generated cases** instantiate operators at named targets. For example, an equality probe can set start and end to zero. The numbers satisfy both property intervals and violate strict ordering. The prediction is 422.
4. **Observed evidence** records a run index, mutation ID, actual status, success schema checks and verdict. A 200 on that equality probe supports an invalid-acceptance finding. A status alone cannot explain implementation intent. Only the controlled experiment assigns ground-truth IDs.

This is a procedural executable ontology with a finite vocabulary. It does not implement OWL entailment, general symbolic reasoning or automatic discovery of domain relations.

## Selection and inference

| Contract fact | Selected case | Reason |
|---|---|---|
| Valid examples | Control | Establish one valid object |
| Required membership | Omit key | Test presence separately from value type |
| Non-nullable property | Set null | Test type independently of bounds |
| Integer interval | One below and one above | Test exclusive outside neighbors using wider arithmetic |
| String length interval | One shorter when possible and one longer | Count Unicode scalar values |
| Integer or string enum | In-range nonmember when one exists | Separate membership from bounds |
| Array | Length neighbors, first-item scalar mutations | Separate cardinality from item constraints |
| Nested object | Apply scalar probes inside it | Preserve other properties at their examples |
| Closed object | Insert an unused key | Test additionalProperties |
| Strict order | Left maximum with right minimum | Violate only ordering when the intervals permit |
| Extended mode | Inclusive endpoints, wrong scalar type, optional omissions, opposite Boolean | Exercise acceptance and non-null type handling |
| Pair mode | Set two adjacent properties to null | Check simultaneous violations with at most eight sorted pairs |

Presence is checked before type and type before bounds. The project extension `x-less-than: [start, end]` requires two required integers and ordered examples. It means start must be strictly smaller than end. Invalid operands suppress the relational check to prevent misleading secondary failures. A relationship implied by disjoint bounds needs no impossible counterexample. Even individually valid endpoints can violate order. Every selected body is evaluated against the whole object before dispatch.

An empty request violation list predicts 200. Any violation predicts 422. This mapping is a project convention. A 200 requires application/json and a matching object. A 422 checks status only. The tester cannot infer the cause of rejection or check that width equals end minus start.

## Machine-readable export

Version 1 JSON contains method, contract, extended, pairs and an ordered rules array. Additive fields include `strategy`, `validation` and `predicates`. The validation map defines the 200/422 convention. Predicate records identify scope, a property path array, keyword, operand and target IDs. An empty path denotes the root and [] denotes an array item. Request links describe selected operators, including potential targets of a random draw. Response links identify candidate success checks based on template expectations. An empty target list is allowed. Neither link implies the check actually ran. Look up the mutation ID in report observations, then inspect the actual status and response violations. Multiple indices can share one ID. In the viewer, open **Explore constraint → mutation links** to follow these edges. The contract contains path, request and response. Each selected rule records mutation_id, case, expected and violations. The case includes the concrete body, target fields, display field, rule name and selection reason. Export and execution consume the same selected rules. ID zero is the control. IDs are scoped to the contract, mode and implementation.

For the extended paired interval model, ID 16 sets start to 10 and end to 0. Both are in range. The only violation is x-less-than on start. ID 17 sets both operands to the smallest shared integer. Equality probes the boundary between < and ≤. This additional case requires both flags and is skipped if the intervals are disjoint or the existing endpoint case already produces equality. ID 18 sets both values to null, producing two type violations. Both predict 422 for different reasons. The extension is specific to this tester.

## Supported OpenAPI profile

Use 3.0 with a numeric patch and exactly one path with one POST or PUT. The path is at most 256 bytes and consists of nonempty slash-separated ASCII alphanumeric, underscore or hyphen segments. Declare a required JSON body and exactly two described responses, 200 with JSON and 422 with description only. Quote YAML status keys. Each media schema can be inline or a single local reference to #/components/schemas/Name. References cannot have siblings. Remote references, chains, parameters and security declarations are unsupported.

Both schemas require type object and 1–32 properties total per schema including child properties. Names use 1–128 UTF-8 bytes without control characters. Required lists must be nonempty when supplied, unique and known. Omission makes every field optional. Boolean additionalProperties defaults to true. Integer bounds and examples use i32 and integer JSON representation. Strings need both length limits and an example, with maximum 256. Boolean accepts an optional Boolean example, defaulting to true. Export includes the effective example. Extended mode selects the opposite value with rule name `true` or `false`. Integer exclusiveMinimum and exclusiveMaximum are Boolean flags with inclusive defaults. Effective integer endpoints use widened arithmetic. Integer and string enum lists require 1–32 unique in-range members and an allowed example. Order operands cannot have enums.

A top-level property can also be an inline object of scalars, or a homogeneous array of scalars with explicit 0 ≤ minItems ≤ maxItems ≤ 8. Nested objects derive examples from their properties. Arrays use minItems copies of the item example. The validator reports the first invalid item when within the maximum length. Array probes mutate index zero when possible. Coverage counts top-level owners. Display labels for child violations use slash separators. Refer to the structured predicate path for property names containing separators.

The profile rejects unknown schema keywords, deeper nesting, composition, floating-point number fields, multipleOf, uniqueness constraints, nullable, patterns, operation parameters, additional status codes and nonliteral routes. Unused document metadata and unused component definitions are outside the validation scope. Server URLs are never used. See [profile.yaml](profile.yaml) for a supported PUT example.

## Strategy semantics

For boundary and ontology testing a complete round visits each selected rule once in seeded order. Repeated rounds shuffle fixed bodies. Endpoints can coincide with examples. A partial round can omit controls and faults. Pair selection samples adjacent fields in sorted order and does not cover all combinations.


Ontology is the default and keeps the original controls, omissions, type and outside-neighbor probes, plus the selected optional extensions. Boundary retains the control, endpoint and outside-neighbor probes and Boolean alternatives. Random uses the example as a template, selects a top-level field uniformly with replacement, then samples a value. Integers are uniform from the declared minimum minus three through maximum plus three. Strings use a uniform length from zero through maxLength plus three and uniformly drawn lowercase ASCII letters. Boolean values use a random bit. Array length ranges from zero through maxItems plus one. Each array element or nested scalar is independently sampled using the same type rules. No enum membership or ordering is enforced while drawing.

The random model exports templates including ID zero as a reference control. Only nonzero IDs are drawn. Template predictions describe the example before substitution. Each observation records the actual `sampled` property value and recomputed violations and expectation. The report also adds `method` and `strategy`. The viewer substitutes the sample when inspecting a linked model. Seeds reproduce draws on the same build and platform, independent of worker completion order. Files have no cryptographic binding.
