"use strict";
const $ = id => document.getElementById(id);
const esc = text => String(text).replaceAll("&","&amp;").replaceAll("<","&lt;").replaceAll(">","&gt;").replaceAll('"',"&quot;");
const pretty = obj => '<pre>'+esc(JSON.stringify(obj,null,2))+'</pre>';
const outcomes = {
  pass:"Passed", accepted_invalid:"Accepted invalid", invalid_response:"Invalid response",
  rejected_valid:"Rejected valid", server_error:"Server error", unexpected_status:"Unexpected status",
  timeout:"Timeout", transport_error:"Transport error", response_limit:"Response limit"
};
const group = o => o.outcome==="pass" ? "Passed" :
  ["timeout","transport_error","response_limit"].includes(o.outcome) ? "Errors" : "Faults";
const tone = o => ({Passed:"green",Errors:"gold",Faults:"pink"})[group(o)];
const text = x => typeof x==="string";
const map = x => x && typeof x==="object" && !Array.isArray(x);
const count = x => Number.isSafeInteger(x) && x>=0;
const fields = x => Array.isArray(x) && x.every(text);
const evidence = x => Array.isArray(x) && x.every(v=>map(v)&&text(v.field)&&text(v.rule));
const tally = x => map(x) && Object.values(x).every(count);
function check(ok,message="Unsupported JSON. Choose a CLI report or a version 1 model in the corresponding input.") {
  if(!ok) throw Error(message);
}
function parseReport(raw) {
  const r=JSON.parse(raw), c=r?.coverage;
  check(map(r)&&text(r.fixture)&&count(r.total)&&r.total>0&&r.total<=10000&&
    Array.isArray(r.observations)&&r.observations.length===r.total&&count(r.round_size)&&
    typeof r.extended==="boolean"&&typeof r.seed==="number");
  if(c!==undefined) check(map(c)&&text(r.path)&&typeof r.pairs==="boolean"&&tally(c.fields)&&
    tally(c.mutation_hits)&&c.mutations_available===r.round_size-1&&r.round_size<=512&&
    Object.keys(c.mutation_hits).every(id=>Number(id)>0&&Number(id)<r.round_size));
  const totals={Passed:0,Faults:0,Errors:0};
  r.observations.forEach((o,i)=>{
    check(map(o)&&o.index===i+1&&text(o.field)&&text(o.rule)&&text(o.outcome)&&Object.hasOwn(outcomes,o.outcome)&&
      evidence(o.request_violations)&&evidence(o.response_violations)&&[200,422].includes(o.expected)&&
      (o.status===null||count(o.status))&&typeof o.accepted_invalid==="boolean"&&
      (!c||(fields(o.fields)&&count(o.mutation_id)&&o.mutation_id<r.round_size)));
    totals[group(o)]++;
  });
  check(totals.Faults===r.faults&&totals.Errors===r.errors&&(r.passed===undefined||r.passed===totals.Passed),
    "Report totals disagree with the observations.");
  return r;
}
function parseModel(raw) {
  const m=JSON.parse(raw);
  check(m?.version===1&&["POST","PUT"].includes(m.method)&&text(m.contract?.path)&&typeof m.extended==="boolean"&&
    typeof m.pairs==="boolean"&&Array.isArray(m.rules)&&m.rules.length>0&&m.rules.length<=512);
  for(const obj of [m.contract.request,m.contract.response]){
    check(obj?.type==="object"&&fields(obj.required)&&map(obj.properties)&&typeof obj.additionalProperties==="boolean"&&
      (!Object.hasOwn(obj,"x-less-than")||fields(obj["x-less-than"]))&&
      Object.values(obj.properties).every(p=>["string","integer","boolean","object","array"].includes(p?.type)));
  }
  m.rules.forEach((r,i)=>check(r?.mutation_id===i&&text(r.case?.rule)&&text(r.case.reason)&&
    fields(r.case.fields)&&map(r.case.body)&&[200,422].includes(r.expected)&&evidence(r.violations)));
  if(m.predicates) check(Array.isArray(m.predicates)&&m.predicates.length<=1024&&m.predicates.every(p=>map(p)&&fields(p.path)&&
    text(p.scope)&&text(p.keyword)&&Array.isArray(p.targets)&&p.targets.length<=m.rules.length&&p.targets.every(i=>count(i)&&i<m.rules.length)));
  return m;
}
function matches(r,m) {
  return (r.method||"POST")===m.method&&(r.strategy||"ontology")===(m.strategy||"ontology")&&Boolean(r.coverage)&&r.path===m.contract.path&&r.extended===m.extended&&r.pairs===m.pairs&&r.round_size===m.rules.length&&
    r.observations.every(o=>{
      const rule=m.rules[o.mutation_id];
      return (o.rule==="random"||rule.expected===o.expected)&&rule.case.rule===o.rule&&rule.case.field===o.field&&
        JSON.stringify(rule.case.fields)===JSON.stringify(o.fields)&&
        (o.rule==="random"?Object.hasOwn(o,"sampled"):JSON.stringify(rule.violations)===JSON.stringify(o.request_violations));
    });
}
let report,model,rawReport,linked,page,filtered;
const pageSize=25;
const icons=[
 "M3 12h5l3-9 4 18 3-9h3",
 "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M7 12l3 3 7-7",
 "M12 3 2 21h20L12 3Zm0 6v5m0 2v2",
 "M7 2h10l5 5v10l-5 5H7l-5-5V7Zm1 6 8 8m0-8-8 8"
];
function chart(title,entries,color,unit){
  const n=entries.filter(([,hits])=>hits>0).length, total=entries.length;
  if(!total) return '<article><h2>'+title+'</h2><p>Unavailable in this report</p></article>';
  const pct=n/total*100;
  return `<article class="${color}"><h2>${title}</h2><div class="chart">
    <div class="ring"><svg viewBox="0 0 110 110"><circle cx="55" cy="55" r="48"/>
    <circle cx="55" cy="55" r="48" pathLength="100" stroke-dasharray="${pct} 100"/></svg>
    <b>${Number(pct.toFixed(1))}%</b></div>
    <div><h2>${n} of ${total} ${unit}</h2><p>Targeted at least once</p>
    <details><summary>View hit counts</summary><div class="hits">${entries.map(([name,hits])=>
      '<div class="hit"><code>'+esc(name)+'</code>'+hits+'</div>').join("")}</div></details></div></div></article>`;
}
function overview(){
  const r=report, c=r.coverage, passed=r.total-r.faults-r.errors;
  const rate=n=>Number((100*n/r.total).toFixed(1))+"% of requests";
  const cards=[["Requests",r.total,"blue",r.strategy==="random"?"Seeded draws":r.round_size+" per round"],["Passed tests",passed,"green",rate(passed)],
    ["Faults",r.faults,"pink",rate(r.faults)],["Execution errors",r.errors,"gold",rate(r.errors)]];
  $("cards").innerHTML=cards.map(([label,n,color,note],i)=>`<article class="${color}">
    <div class="metric">${label}<svg viewBox="0 0 24 24"><path d="${icons[i]}"/></svg></div>
    <div class="number">${n.toLocaleString()}</div><small>${note}</small></article>`).join("");
  const names=new Map(r.observations.map(o=>[o.mutation_id,o.rule]));
  const hits=Array.from({length:c?.mutations_available||0},(_,i)=>
    ["#"+(i+1)+" "+(names.get(i+1)|| (linked?model.rules[i+1].case.rule:"")),c.mutation_hits[i+1]||0]);
  $("charts").innerHTML=chart("Field coverage",Object.entries(c?.fields||{}),"","fields")+
    chart("Mutation coverage",hits,"blue","mutations");
  $("category").replaceChildren(...["All requests","Faults","Errors","Passed"].map(label=>
    new Option(label+" ("+(label==="All requests"?r.total:r.observations.filter(o=>group(o)===label).length)+")",label)));
  $("category").value=r.faults?"Faults":r.errors?"Errors":"All requests";
  $("search").value="";
  categories();
}
function categories(){
  const list=report.observations.filter(o=>$("category").value==="All requests"||group(o)===$("category").value);
  $("outcome").replaceChildren(new Option("All outcomes",""),...[...new Set(list.map(o=>o.outcome))].map(k=>new Option(outcomes[k],k)));
  filter();
}
function filter(){
  const query=$("search").value.trim().toLowerCase();
  filtered=report.observations.filter(o=>($("category").value==="All requests"||group(o)===$("category").value)&&
    (!$("outcome").value||o.outcome===$("outcome").value)&&
    [o.field,o.rule,o.expected,o.status,o.outcome,outcomes[o.outcome],"#"+o.index].join(" ").toLowerCase().includes(query));
  page=0;
  rows();
}
function rows(){
  const start=page*pageSize, list=filtered.slice(start,start+pageSize);
  $("rows").innerHTML=list.map(o=>`<tr data-index="${o.index}" class="${tone(o)}">
    <td>#${String(o.index).padStart(3,"0")}</td><td>${esc(o.field||"(object)")}</td><td>${esc(o.rule)}</td>
    <td>${o.expected}</td><td>${o.status??"—"}</td><td><span class="badge">${outcomes[o.outcome]}</span></td>
    <td><button>Inspect →</button></td></tr>`).join("");
  $("count").textContent=list.length?`${start+1}–${start+list.length} of ${filtered.length} requests`:"No matching requests";
  $("prev").disabled=!page;
  $("next").disabled=start+list.length>=filtered.length;
}
function violations(items){
  return items.length?items.map(v=>'<div class="hit">'+esc(v.field||"(object)")+'<code>'+esc(v.rule)+'</code></div>').join(""):"None recorded";
}
function inspect(o){
  const rule=linked?model.rules[o.mutation_id]:null;
  const body=rule&&o.rule==="random"?{...rule.case.body,[o.field]:o.sampled}:rule?.case.body;
  $("detail").innerHTML=`<h2>Request #${o.index}</h2><p>${esc(o.field||"(object)")} · ${esc(o.rule)} · ${outcomes[o.outcome]}</p>
    <div class="split"><div class="node">Expected HTTP<strong>${o.expected}</strong></div>
    <div class="node ${tone(o)}">Actual HTTP<strong>${o.status??"No status"}</strong></div></div>
    ${o.accepted_invalid?'<p class="badge pink">Invalid input received 200</p>':""}
    <h3>Request violations</h3>${violations(o.request_violations)}
    <h3>Response violations</h3>${violations(o.response_violations)}
    <p>Raw HTTP bodies are absent from CLI reports. Only JSON successes undergo schema validation.</p>
    ${rule?'<h3>Model request · mutation #'+rule.mutation_id+'</h3>'+esc(rule.case.reason)+pretty(body):
    '<p>No linked model. Import an ontology from the same contract, flags and build to inspect planned bodies.</p>'}
    <details><summary>Original observation</summary>${pretty(o)}</details>`;
  if(rule){
    const jump=document.createElement("button");
    jump.textContent="Trace through model →";
    jump.onclick=()=>{$("inspector").close();view(true);$("rule").value=o.mutation_id;$("rule").onchange();$("rule").scrollIntoView()};
    $("detail").append(jump);
  }
  $("inspector").showModal();
  $("inspector").scrollTop=0;
}
function entity(label,obj){
  const relation=obj["x-less-than"];
  return `<article><h2>${label}</h2><p>Object · additional properties ${obj.additionalProperties?"allowed":"forbidden"}</p>
    ${Object.entries(obj.properties).map(([key,p])=>{
      const {type,...constraints}=p;
      return '<div class="hit"><code>'+esc(key)+'</code>'+type+' · '+(obj.required.includes(key)?"required":"optional")+'</div>'+
        '<small>'+Object.entries(constraints).map(([k,v])=>esc(k+" "+JSON.stringify(v))).join(" · ")+'</small>';
    }).join("")}
    <h3>Relationship</h3>${relation?'<div class="node">'+esc(relation.join(" < "))+' · strict order</div>':"None declared"}</article>`;
}
function knowledge(){
  if(!model){
    $("knowledge").innerHTML="<article>Import an ontology JSON generated with <code>--export-model</code> to explore the schema and selected mutations.</article>";
    return;
  }
  const c=model.contract;
  $("knowledge").innerHTML=`<div class="entities">${entity("Request schema",c.request)}${entity("Success schema",c.response)}</div>
    <article><h2>Mutation selection</h2>
    <p>${linked?"Report and plan agree on observed rules. Verify that both came from the same contract and build.":"Independent model · no matching report linked."}</p>
    <select aria-label="Selected rule" id="rule"></select><div id="reason"></div></article>`;
  const select=$("rule");
  model.rules.forEach(r=>select.add(new Option("#"+r.mutation_id+" · "+(r.case.field||"object")+" / "+r.case.rule,r.mutation_id)));
  if(model.predicates?.length){
    const browse=document.createElement("details");
    browse.innerHTML="<summary>Explore constraint → mutation links</summary>";
    for(const p of model.predicates){
      const row=document.createElement("div");
      row.className="hit";
      const label=document.createElement("span");
      label.textContent=[p.scope,...p.path,p.keyword].join(" / ")+" · "+JSON.stringify(p.operand);
      row.append(label);
      if(p.targets.length){
        const jump=document.createElement("select");
        jump.setAttribute("aria-label",label.textContent);
        jump.add(new Option(p.targets.length+" links",""));
        for(const id of p.targets)jump.add(new Option("#"+id+" "+model.rules[id].case.rule,id));
        jump.onchange=()=>{
          if(!jump.value)return;
          select.value=jump.value;
          select.onchange();
          jump.value="";
          browse.open=false;
          select.scrollIntoView();
        };
        row.append(jump);
      }else row.append("No selected mutation");
      browse.append(row);
    }
    select.before(browse);
  }
  select.onchange=()=>{
    const r=model.rules[select.value], k=r.case;
    $("reason").innerHTML=`<div class="flow"><div class="node">Target<strong>${esc(k.field||"Object")}</strong></div><span>→</span>
      <div class="node blue">Selected rule<strong>${esc(k.rule)}</strong>${esc(k.reason)}</div><span>→</span>
      <div class="node">Predicted HTTP<strong>${r.expected}</strong>${violations(r.violations)}</div></div>
      <h3>Planned request</h3>${pretty(k.body)}`;
    if(r.case.rule==="random"){
      $("reason").querySelector(".flow .node:last-child").textContent="Re-evaluate each sampled body → 200 or 422";
      $("reason").querySelector("h3").textContent="Template before sampling";
    }
    const facts=(model.predicates||[]).filter(p=>p.targets.includes(r.mutation_id));
    const trace=document.createElement("div");
    trace.innerHTML="<h3>Linked predicates</h3>"+(facts.map(p=>'<div class="hit">'+esc(p.scope+" / "+p.path.join(" / "))+'<code>'+esc(p.keyword+" "+JSON.stringify(p.operand))+'</code></div>').join("")||"No explicit links in this rule.");
    if(linked){
      const seen=report.observations.filter(o=>o.mutation_id===r.mutation_id);
      trace.innerHTML+="<h3>Observed evidence · "+seen.length+" attempts</h3>";
      for(const o of seen.slice(0,25)){
        const btn=document.createElement("button");
        btn.textContent="#"+o.index+" · "+o.expected+" → "+(o.status??"—")+" · "+outcomes[o.outcome];
        btn.onclick=()=>inspect(o);
        trace.append(btn);
      }
      if(seen.length>25) trace.append("First 25 shown. See Overview for all requests.");
    }
    $("reason").append(trace);
  };
  select.onchange();
}
function view(isModel){
  $("overview").hidden=isModel;
  $("knowledge").hidden=!isModel;
  $("overviewTab").setAttribute("aria-current",String(!isModel));
  $("modelTab").setAttribute("aria-current",String(isModel));
  $("title").textContent=isModel?"Knowledge model":"Conformance overview";
  const demo=rawReport===demoReport||report.fixture.startsWith("embedded");
  $("badge").textContent=isModel?(model?(linked&&demo?"Demo model":"Ontology v1"):"No ontology"):(demo?"Demonstration results":"Imported report");
  const seed=Number.isSafeInteger(report.seed)?report.seed:rawReport.match(/"seed"\s*:\s*(\d+)/)?.[1]||"see file";
  const source=isModel?model:report;
  const route=isModel?model?.contract.path:report.path;
  $("meta").textContent=source?[route&&(source.method||"POST")+" "+route,source.strategy||"ontology",isModel?model.rules.length+" selected rules":report.fixture,
    !isModel&&"Seed "+seed,source.extended?"Extended":"Standard",source.pairs&&"Pairs"].filter(Boolean).join("   ·   "):"";
}
function render(isModel){
  linked=Boolean(model&&matches(report,model));
  overview();
  knowledge();
  view(isModel);
}
function reset(){
  rawReport=demoReport;
  report=parseReport(rawReport);
  model=parseModel(demoModel);
  render(false);
}
$("reset").onclick=reset;
$("overviewTab").onclick=()=>view(false);
$("modelTab").onclick=()=>view(true);
$("category").onchange=categories;
$("outcome").onchange=filter;
$("search").oninput=filter;
$("prev").onclick=()=>{page--;rows()};
$("next").onclick=()=>{page++;rows()};
$("rows").onclick=e=>{
  const row=e.target.closest("tr");
  if(row) inspect(report.observations[row.dataset.index-1]);
};
$("import").onclick=()=>{
  $("error").textContent="";
  $("modelFile").value=$("reportFile").value="";
  $("files").showModal();
};
$("load").onclick=async()=>{
  const r=$("reportFile").files[0], m=$("modelFile").files[0];
  $("load").disabled=true;
  try{
    check(r||m,"Choose at least one file.");
    check([r,m].every(f=>!f||f.size<=32*1024*1024),"Each file must be 32 MiB or smaller.");
    const raw=r?await r.text():rawReport;
    const nextReport=r?parseReport(raw):report;
    const nextModel=m?parseModel(await m.text()):null;
    report=nextReport;
    model=nextModel;
    rawReport=raw;
    render(!r);
    $("files").close();
  }catch(e){
    $("error").textContent=e instanceof SyntaxError?"Invalid JSON. Check the selected files.":e.message;
  }finally{
    $("load").disabled=false;
  }
};
$("export").onclick=()=>{
  const link=document.createElement("a");
  link.href=URL.createObjectURL(new Blob([rawReport],{type:"application/json"}));
  link.download="conformance-report.json";
  link.click();
  setTimeout(()=>URL.revokeObjectURL(link.href),1000);
};
reset();
