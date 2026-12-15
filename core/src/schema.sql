
pragma user_version=1;
create table project(name,entity,account,start,end,archived default 0);
create table sources(id integer primary key,name,hash unique,config,data blob);
create table issues(source,rowno,reason);
create table records(id integer primary key,source,rowno,side,namespace,opening,day,amount integer,currency,ref,note,original);
create index by_ref on records(side,ref);
create table audit(id integer primary key,stamp default current_timestamp,action,details);
create table rules(id integer primary key,config);
create table runs(id integer primary key,rule,inputs,result);
create table decisions(id integer primary key,run,action,reason,undo integer unique references decisions(id));
create table allocations(decision references decisions(id),record integer references records(id),value integer,primary key(decision,record));
create index by_record on allocations(record);
create view ledger as select r.*,amount-coalesce((select sum(value) from allocations where record=r.id),0) residual from records r;

-- migration:2
create table corrections(id integer primary key,record integer,prior integer,value integer,reason);
create table reviews(id integer primary key,run integer,record integer,action,reason);
create index review_record on reviews(record);
create table closures(id integer primary key,run integer,action,snapshot);
create table stale(run integer primary key);
pragma user_version=2;

create table attributes(record integer primary key references records(id),fields text);
