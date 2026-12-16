"""Parse the shipped GBNF subset and exercise every normalized sample statement.
No call to the production parser. Python 3.10+ and pyparsing 3.x.
"""
import json,re,sys
from pathlib import Path
import pyparsing as pp
base=Path(__file__).resolve().parents[1]
src=(base/'schemas/cadbereit.gbnf').read_text('utf8')
pp.ParserElement.set_default_whitespace_chars("")
pp.ParserElement.enable_packrat(cache_size_limit=50000)
def build(text):
    defs=dict(line.split(' ::= ',1) for line in text.splitlines() if line.strip() and not line.startswith('#'))
    refs={name:pp.Forward() for name in defs}
    for name,rhs in defs.items():
        tokens=re.findall(r'"(?:\\.|[^"\\])*"|\[(?:\\.|[^\]\\])*\]|[a-z][a-z-]*|[|()*?+]|[^\s]',rhs)
        def block():
            choices=[]
            while True:
                seq=[]
                while tokens and tokens[0] not in ('|',')'):
                    t=tokens.pop(0)
                    if t=='(':
                        atom=block()
                        assert tokens.pop(0)==')'
                    elif t.startswith('['):atom=pp.Regex(t)
                    elif t.startswith('"'):atom=pp.Literal(json.loads(t))
                    else:atom=refs[t]
                    if tokens and tokens[0] in ('?','*','+'):
                        atom={'?':pp.Optional,'*':pp.ZeroOrMore,'+':pp.OneOrMore}[tokens.pop(0)](atom)
                    seq.append(atom)
                choices.append(pp.And(seq))
                if not tokens or tokens[0]!='|':break
                tokens.pop(0)
            return pp.MatchFirst(choices)
        refs[name]<<=block()
        assert not tokens,tokens
    return refs
def normalize(text):
    # The generator uses one line per definition. Remove comments and join
    # continued lines while leaving quoted text untouched.
    statements=[]
    continuing=False
    depth=0
    for line in text.splitlines():
        bits=[]
        for t in re.findall(r'"(?:\\.|[^"\\])*"|//|.',line):
            if t in ('#','//'):break
            if t in ('(','['):depth+=1
            if t in (')',']'):depth-=1
            bits.append(t)
        line=''.join(bits).strip()
        if not line:continue
        if statements and (continuing or line.startswith('|')):statements[-1]+=' '+line
        else:statements.append(line)
        continuing=depth>0
    assert depth==0
    return statements

if __name__=="__main__":
    sys.setrecursionlimit(5000)
    rules=build(src)
    total=0
    for source in sorted([*(base/'examples').glob('*.ap'),*(base/'agents').glob('*/*.ap')]):
        for line in normalize(source.read_text('utf8')):
            try:rules['stmt'].parse_string(line,parse_all=True)
            except pp.ParseBaseException as exc:raise ValueError((source.name,line,exc.loc)) from None
            total+=1
    rules['root'].parse_string('fill("job",start="009")\nfill("a_section",code="AB-04")',parse_all=True)
    rules['root'].parse_string('set W = 7200\nset B = 990\ndel("unused")',parse_all=True)
    rules['root'].parse_string('edit("win1",width=1800)\nreplace_text("A","B",field="name",type="room",expect=1)',parse_all=True)
    for invalid in ['W = )','foo(x=2)','x = u(a=4,3)','b = 2 ** 4','x="']:
        assert not rules['stmt'].matches(invalid)
    print(total,'statements in generator grammar, batch and negative examples OK')
