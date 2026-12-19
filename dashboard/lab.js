"use strict";
const hosted=location.protocol==="http:"&&location.hostname==="127.0.0.1";
async function api(name,data){
  const headers={"X-Schema-Lab":"1"};
  const options={headers,redirect:"error"};
  if(data){
    headers["Content-Type"]="application/json";
    options.method="POST";
    options.body=JSON.stringify(data);
  }
  const response=await fetch("/api/"+name,options);
  if(!response.ok) throw Error((await response.text()).slice(0,250));
  return response.json();
}
function plot(data){
  check(Array.isArray(data.summary)&&data.summary.length===6&&count(data.budget)&&Array.isArray(data.seeds),"Expected experiment results.json");
  const plots=document.createElement("div");
  plots.textContent=data.budget+" requests per implementation · "+data.seeds.length+" seeds · mean ± population SD";
  for(const path of ["/tickets","/ranges"]){
    const panel=document.createElement("article");
    panel.innerHTML="<h2>"+path+" · unique defect detection</h2>";
    for(const strategy of ["random","boundary","ontology"]){
      const row=data.summary.find(r=>r.path===path&&r.strategy===strategy);
      const format=(metric,scale=1)=>[metric.mean,metric.sd].map(x=>{
        check(Number.isFinite(x)&&x>=0,"Invalid measurement");
        return (x*scale).toFixed(1);
      }).join(" ± ");
      const pct=format(row.detection_rate,100);
      const first=row.first?format(row.first)+" (n="+esc(row.first.n)+")":"no detections";
      panel.innerHTML+=`<h3 class="hit">${strategy}<span>${pct}%</span></h3>
        <progress aria-label="${strategy} detection" max="1" value="${row.detection_rate.mean}"></progress>
        <small>Unique ${format(row.unique)} · Fault observations ${format(row.observations)} · Runtime ${format(row.elapsed_ms)} ms</small>
        <details><summary>Coverage and errors</summary>
        Fields ${format(row.field_coverage,100)}% · Plan ${format(row.mutation_coverage,100)}%<br>
        False positives ${format(row.false_positives)} · Missed defects ${format(row.false_negatives)}<br>
        Requests to first detection among detecting trials · ${first}</details>`;
    }
    plots.append(panel);
  }
  $("plots").replaceChildren(plots);
}
$("experiments").onclick=async()=>{
  $("comparison").showModal();
  if(hosted&&!$("plots").childElementCount){
    try{plot(await api("reference"))}catch(e){$("trialError").textContent=e.message}
  }
};
$("trialFile").onchange=async e=>{
  try{
    const file=e.target.files[0];
    check(file?.size<=1024*1024,"Select experiment JSON up to 1 MiB");
    plot(JSON.parse(await file.text()));
    $("trialError").textContent="";
  }catch(err){$("trialError").textContent=err.message}
};
if(hosted){
  document.querySelector(".offline").textContent="Local lab";
  $("labTab").hidden=false;
  const runs=[];
  let specs,custom,timer,generation=0;
  function display(entry){
    report=entry.report;
    rawReport=JSON.stringify(report,null,2);
    model=entry.model;
    render(false);
    $("lab").close();
  }
  function busy(active){
    $("run").disabled=active;
    $("stop").disabled=!active;
  }
  function failure(err){
    $("message").textContent=err.message;
    busy(false);
  }
  async function poll(epoch=generation){
    clearTimeout(timer);
    try{
      const state=await api("status");
      if(epoch!==generation)return;
      busy(state.state==="running");
      if(state.state==="running"){
        $("progress").max=state.total;
        $("progress").value=state.completed;
        $("message").textContent=state.completed+" / "+state.total+" completed";
        timer=setTimeout(()=>poll(epoch),180);
      }else if(state.state==="complete"){
        $("progress").value=$("progress").max;
        $("message").textContent="Completed";
        const entry={report:parseReport(JSON.stringify(state.report)),model:parseModel(JSON.stringify(state.model))};
        runs.unshift(entry);
        runs.splice(5);
        $("history").replaceChildren(...runs.map(item=>{
          const b=document.createElement("button"),r=item.report;
          b.textContent=[r.path,r.strategy,r.fixture,"seed "+r.seed,r.total+" requests",r.faults+" faults"].join(" · ");
          b.onclick=()=>display(item);
          return b;
        }));
        display(entry);
      }else $("message").textContent=state.message||state.state;
    }catch(e){failure(e)}
  }
  $("labTab").onclick=async()=>{
    $("lab").showModal();
    try{
      specs??=await api("specs");
      if(!$("run").disabled&&(await api("status")).state==="running")poll();
    }catch(e){failure(e)}
  };
  $("specFile").onchange=async e=>{
    try{
      const file=e.target.files[0];
      check(file?.size<=65536,"Select a contract up to 64 KiB");
      custom=await file.text();
      $("preset").value="custom";
      $("message").textContent="Loaded "+file.name;
    }catch(err){failure(err)}
  };
  $("strategy").onchange=()=>{
    $("extended").disabled=$("pairs").disabled=$("strategy").value!=="ontology";
  };
  $("run").onclick=async()=>{
    try{
      for(const input of document.querySelectorAll(".config input[type=number]")){
        input.required=true;
        if(!input.reportValidity())return;
      }
      const epoch=++generation;
      busy(true);
      const strategy=$("strategy").value, preset=$("preset").value;
      const spec=preset==="custom"?custom:specs[preset];
      await api("run",{spec,strategy,seed:+$("seed").value,cases:+$("budget").value,rate:+$("rate").value,
        concurrency:+$("workers").value,correct:$("service").value==="correct",
        extended:strategy==="ontology"&&$("extended").checked,pairs:strategy==="ontology"&&$("pairs").checked});
      if(epoch===generation)poll(epoch);
    }catch(e){failure(e)}
  };
  $("stop").onclick=async()=>{
    clearTimeout(timer);
    generation++;
    try{await api("stop",{});await poll()}catch(e){failure(e)}
  };
}
