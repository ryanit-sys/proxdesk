const $ = selector => document.querySelector(selector);
const machines = [
  {id:101,name:'web',cluster:'North',node:'pve-01',on:true,cmd:'systemctl is-active nginx',out:'active'},
  {id:102,name:'api',cluster:'North',node:'pve-01',on:false,cmd:'uptime',out:'09:42:12 up 1 min, 1 user'},
  {id:201,name:'db',cluster:'West',node:'pve-02',on:true,cmd:'df -h /data',out:'/dev/vdb1   240G   54G   186G'}
];
const tree = $('#tree'), tabs = $('.tabs'), dialog = $('dialog');
const sessions = new Set([machines[0]]);
let active = machines[0], pending, lang = new URLSearchParams(location.search).get('lang');
if (!lang) { try { lang = localStorage.getItem('proxdesk-lang') } catch {} }
const tr = (en,vi) => lang==='vi'?vi:en;
function button(parent,label,handler,cls=''){
  const b=document.createElement('button');
  b.type='button'; b.className=cls; b.textContent=label; b.onclick=handler;
  parent.append(b); return b;
}
function branch(parent,name,cls){
  const group=document.createElement('details');
  group.open=true; group.className=cls;
  const summary=document.createElement('summary');
  summary.textContent=name; group.append(summary); parent.append(group);
  return group;
}
function closeSession(vm){
  sessions.delete(vm);
  if(active===vm) active=Array.from(sessions).pop();
  render();
}
function connect(vm){
  if(!vm.on){promptPower(vm);return}
  sessions.add(vm); active=vm; render();
}
function promptPower(vm){
  pending=vm;
  const action=vm.on?tr('Stop','Tắt'):tr('Start','Bật');
  dialog.querySelector('h3').textContent=action+' VM '+vm.id+' · '+vm.name+'?';
  dialog.querySelector('p').textContent=vm.cluster+' / '+vm.node+' · '+tr('Simulation only','Chỉ mô phỏng');
  dialog.querySelector('[value=ok]').textContent=action+' VM';
  dialog.returnValue='cancel'; dialog.showModal();
}
dialog.onclose=()=>{
  if(dialog.returnValue!=='ok') return;
  pending.on=!pending.on;
  if(!pending.on) closeSession(pending); else render();
};
for(const cluster of new Set(machines.map(m=>m.cluster))){
  const group=branch(tree,cluster,'cluster');
  const members=machines.filter(m=>m.cluster===cluster);
  for(const node of new Set(members.map(m=>m.node))){
    const host=branch(group,node,'node');
    for(const vm of members.filter(m=>m.node===node)){
      const row=document.createElement('div');row.className='vm'; host.append(row);
      const name=button(row,vm.id+' '+vm.name,null,'name');
      name.ondblclick=()=>connect(vm);
      name.onclick=e=>{
        if(e.detail===0) connect(vm);
        else if(e.detail===1 && vm.tap && Date.now()-vm.tap<400){vm.tap=0;connect(vm)}
        else vm.tap=Date.now();
      };
      vm.row=row;vm.nameButton=name;
      vm.power=button(row,'',()=>promptPower(vm),'power');
    }
  }
}
function render(){
  for(const vm of machines){
    vm.row.classList.toggle('on',active===vm);
    vm.row.classList.toggle('running',vm.on);
    vm.power.textContent=vm.on?'⏻':'▶';
    vm.power.title=(vm.on?tr('Stop','Tắt'):tr('Start','Bật'))+' VM '+vm.id;
    vm.power.setAttribute('aria-label',vm.power.title);
    vm.nameButton.title=vm.on?tr('Double-click for SSH','Nhấp đúp để mở SSH'):tr('Stopped','Đã tắt');
  }
  tabs.replaceChildren();
  for(const vm of sessions){
    const tab=button(tabs,'● '+vm.name,()=>connect(vm));
    tab.setAttribute('aria-pressed',String(vm===active));
    const x=button(tabs,'×',()=>closeSession(vm),'close');
    x.setAttribute('aria-label',tr('Close ','Đóng ')+vm.name);
    if(active===vm) tabs.scrollLeft=tab.offsetLeft;
  }
  const term=$('#terminal');
  term.replaceChildren();
  if(active){
    const prompt=()=>{const el=document.createElement('em');el.textContent='ops@'+active.name;term.append(el,':~$ ')};
    prompt();term.append('hostname\n'+active.name+'\n\n');
    prompt();term.append(active.cmd+'\n'+active.out+'\n\n');
    prompt();term.append('▊');
  }else term.textContent=tr('Double-click a running VM to open SSH.','Nhấp đúp vào VM đang chạy để mở SSH.');
  $('#status').textContent=tr('Sample data','Dữ liệu mẫu')+' · '+machines.filter(m=>m.on).length+'/3 VM '+tr('running','đang chạy')+' · '+sessions.size+' SSH';
}
function language(value){
  lang=value==='vi'?'vi':'en';
  document.documentElement.lang=lang;
  document.title=tr('ProxDesk — Proxmox & SSH for Windows','ProxDesk — Quản lý Proxmox và SSH trên Windows');
  document.querySelectorAll('[data-lang]').forEach(b=>b.setAttribute('aria-pressed',String(b.dataset.lang===lang)));
  try{localStorage.setItem('proxdesk-lang',lang)}catch{}
  renderReviews();
  render();
}
document.querySelectorAll('[data-lang]').forEach(b=>b.onclick=()=>{
  const url=new URL(location.href);
  url.searchParams.set('lang',b.dataset.lang);
  history.replaceState(null,'',url);
  language(b.dataset.lang);
});
const reviews = new Map();
let selected=0, reviewState='loading';
function paintStars(n){
  [...$('#stars').children].forEach((b,i)=>{
    b.classList.toggle('lit',i<n);
    b.setAttribute('aria-pressed',String(i+1===selected));
    b.setAttribute('aria-label',(i+1)+' / 5');
  });
}
function renderReviews(){
  paintStars(selected);
  const n=reviews.size;
  const average=n?([...reviews.values()].reduce((a,b)=>a+b,0)/n).toLocaleString(lang,{minimumFractionDigits:1,maximumFractionDigits:1}):0;
  $('#score').textContent=reviewState==='loading'?'…':reviewState==='error'?tr('Ratings unavailable','Chưa tải được đánh giá'):
    n?average+' / 5 ★ · '+n+tr(n===1?' review':' reviews',' đánh giá'):tr('No reviews yet','Chưa có đánh giá');
  if(selected){
    const params=new URLSearchParams({title:'[ProxDesk rating] '+selected+'/5',body:tr('I rate ProxDesk ','Tôi đánh giá ProxDesk ')+selected+'/5.'});
    $('#review').href='https://github.com/ryanit-sys/proxdesk/issues/new?'+params;
    $('#review').setAttribute('aria-disabled','false');
  }
}
for(let i=1;i<=5;i++){
  const b=button($('#stars'),'★',()=>{selected=i;renderReviews()});
  b.onmouseenter=()=>paintStars(i);
}
$('#stars').onmouseleave=()=>paintStars(selected);
language(lang);
async function loadReviews(){
  try{
    for(let page=1;;page++){
      const response=await fetch('https://api.github.com/repos/ryanit-sys/proxdesk/issues?state=all&sort=created&direction=desc&per_page=100&page='+page,{credentials:'omit'});
      if(!response.ok)throw Error();
      const items=await response.json();
      for(const item of items){
        const match=/^\[ProxDesk rating\] ([1-5])\/5$/.exec(item.title);
        if(match&&!item.pull_request&&item.user?.type==='User'&&!reviews.has(item.user.id))reviews.set(item.user.id,Number(match[1]));
      }
      if(items.length<100)break;
    }
    reviewState='ready';
  }catch{reviewState='error'}
  renderReviews();
}
loadReviews();
