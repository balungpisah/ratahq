# Gates: Vision and product boundary

Historical gate record: preserved as evidence of the initial passport-first build; not current readiness evidence.
historical: true

Scope: Stable north star, problem definition, infrastructure boundary, and founding laws.

- [x] G1: Four vision concepts exist with conformant frontmatter.
  CHECK: ruby -ryaml -e 'fs=%w[knowledge/vision/north-star.md knowledge/vision/problem.md knowledge/vision/product-boundary.md knowledge/vision/founding-laws.md]; fs.each{|f| s=File.read(f,encoding:"UTF-8"); abort unless s.valid_encoding?; p=s.split(/^---\s*$\n?/,3); abort unless p.length==3; y=YAML.safe_load(p[1],permitted_classes:[],aliases:false); %w[type title description tags status].each{|k| abort if !y.key?(k)||y[k].nil?||(y[k].respond_to?(:empty?)&&y[k].empty?)}; abort unless y["description"].is_a?(String)&&y["description"].match?(/\A[^.!?]+[.!?]\z/); abort unless %w[draft stable deprecated].include?(y["status"]); abort if y.key?("timestamp")}; puts "VISION_FILES_OK"'
  EXPECT: VISION_FILES_OK
  EVIDENCE: VISION_FILES_OK

- [x] G2: The north star explicitly connects contribution, passport evidence, external job-market applications, concise rating, attack resistance, and person control.
  CHECK: for term in contribution passport evidence job-market rating attack-resistant person.control; do rg -qi "$term" knowledge/vision/north-star.md || exit 1; done && echo NORTH_STAR_CONNECTED
  EXPECT: NORTH_STAR_CONNECTED
  EVIDENCE: NORTH_STAR_CONNECTED

- [x] G3: Product boundaries explicitly exclude marketplace ownership, ranking authority, and hiring decisions.
  CHECK: for term in 'job listings' marketplace 'ranking authority' 'hiring decision'; do rg -qi "$term" knowledge/vision/product-boundary.md || exit 1; done && echo BOUNDARIES_EXPLICIT
  EXPECT: BOUNDARIES_EXPLICIT
  EVIDENCE: BOUNDARIES_EXPLICIT

- [x] G4: Expert reread confirms the vision is outcome-led, not an implementation or legacy-Grid restatement.
  EVIDENCE: Expert reread of all four files: outcome stated at knowledge/vision/north-star.md:15-25; infrastructure limits at knowledge/vision/product-boundary.md:15-42; mechanism neutrality explicit at knowledge/vision/founding-laws.md:57-59; no Grid vocabulary or concrete technology selection found.
