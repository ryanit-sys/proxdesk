const el=id=>document.getElementById(id);
let githubStars=null;
function githubLabel(){
 const vi=document.documentElement.lang==='vi';
 el('ghCount').parentElement.setAttribute('aria-label',vi?'Sao trên GitHub':'GitHub stars');
 if(githubStars!==null){
  const count=githubStars.toLocaleString(vi?'vi-VN':'en-US');
  el('ghCount').textContent=count;
  el('ghCount').parentElement.setAttribute('aria-label',count+(vi?' sao trên GitHub':' GitHub stars'));
 }
}

githubLabel();
const tabs=document.querySelectorAll('.tabs button');
tabs.forEach((btn,i)=>btn.onclick=()=>{
 tabs.forEach((b,j)=>b.setAttribute('aria-pressed',String(i===j)));
 ['web','db'].forEach((id,j)=>el(id).classList.toggle('on',i===j));
 el('term').hidden=i===1;el('second').hidden=i===0;
});
const themes=document.querySelectorAll('#themes button');
themes.forEach(btn=>btn.onclick=()=>{
 themes.forEach(b=>b.setAttribute('aria-pressed',String(btn===b)));
 document.querySelector('.window').dataset.theme=btn.textContent;
});
document.querySelectorAll('.switch a').forEach(a=>a.onclick=()=>{a.hash=location.hash});
const repo='ryanit-sys/proxdesk',ratings=new Map();
fetch('https://api.github.com/repos/'+repo,{credentials:'omit'}).then(r=>r.json()).then(d=>{
 if(!Number.isInteger(d.stargazers_count))throw Error();
 githubStars=d.stargazers_count;
 githubLabel()
}).catch(()=>el('ghCount').textContent='↗');
let rating=0,statusText='loading';
function ratingText(){
 const vi=document.documentElement.lang==='vi',n=ratings.size;
 el('score').textContent=statusText==='error'?(vi?'Chưa tải được điểm':'Ratings unavailable'):statusText==='loading'?'…':n?(Array.from(ratings.values()).reduce((a,b)=>a+b,0)/n).toLocaleString(vi?'vi-VN':'en-US',{minimumFractionDigits:1,maximumFractionDigits:1})+' / 5 ★ · '+n+(vi?' đánh giá':n===1?' review':' reviews'):(vi?'Chưa có đánh giá':'No ratings yet');
 if(rating){
 const query=new URLSearchParams({title:'[ProxDesk rating] '+rating+'/5',body:vi?'Tôi đánh giá ứng dụng '+rating+'/5 sao.':'I rate ProxDesk '+rating+'/5 stars.'});
 el('sendRating').href='https://github.com/'+repo+'/issues/new?'+query;
 el('sendRating').setAttribute('aria-disabled','false')
 }
}
function paint(n){for(let i=1;i<=5;i++){el('star'+i).classList.toggle('lit',i<=n);el('star'+i).setAttribute('aria-pressed',String(i===rating))}}
for(let i=1;i<=5;i++){const b=el('star'+i);b.onclick=()=>{rating=i;paint(i);ratingText()};b.onmouseenter=()=>paint(i)}
el('stars').onmouseleave=()=>paint(rating);

ratingText();
(async()=>{
 try{
 for(let page=1;;page++){
 const res=await fetch('https://api.github.com/repos/'+repo+'/issues?state=all&sort=created&direction=desc&per_page=100&page='+page,{credentials:'omit'});
 if(!res.ok)throw Error();
 const list=await res.json();
 for(const item of list){
 const m=/^\[ProxDesk rating\] ([1-5])\/5$/.exec(item.title);
 if(m&&!item.pull_request&&item.user?.type==='User'&&!ratings.has(item.user.id))ratings.set(item.user.id,Number(m[1]));
 }
 if(list.length<100)break;
 if(page===10)throw Error();
 }
 statusText='ready'
 }catch{statusText='error'}
 ratingText()
})();
