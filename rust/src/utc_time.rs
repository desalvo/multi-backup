//! UTC timestamp compatibility for persisted manifests and S3 signatures.
//! Calendar arithmetic/parsing is supplied by the maintained time crate.
//! Preserve the previous chrono wire formats; never compare retention as text.
use time::{OffsetDateTime,Duration,format_description::well_known::Rfc3339};

pub fn now()->OffsetDateTime{OffsetDateTime::now_utc()}
fn basic_date(t:OffsetDateTime)->String{
    format!("{:04}{:02}{:02}",t.year(),t.month() as u8,t.day())
}
pub fn s3_day(t:OffsetDateTime)->String{basic_date(t.to_offset(time::UtcOffset::UTC))}
pub fn s3_stamp(t:OffsetDateTime)->String{
    let t=t.to_offset(time::UtcOffset::UTC);
    format!("{}T{:02}{:02}{:02}Z",basic_date(t),t.hour(),t.minute(),t.second())
}
pub fn compact_micros(t:OffsetDateTime)->String{
    let s=s3_stamp(t);format!("{}{:06}Z",&s[..s.len()-1],t.microsecond())
}
fn prefix(t:OffsetDateTime)->String{
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",t.year(),t.month() as u8,t.day(),t.hour(),t.minute(),t.second())
}
/// Equivalent to chrono's AutoSi and use_z=false for UTC.
pub fn rfc3339_auto(t:OffsetDateTime)->String{
    let t=t.to_offset(time::UtcOffset::UTC);let n=t.nanosecond();
    let fractional=if n==0{String::new()}else if n%1_000_000==0{format!(".{:03}",n/1_000_000)}
        else if n%1000==0{format!(".{:06}",n/1000)}else{format!(".{n:09}")};
    format!("{}{fractional}+00:00",prefix(t))
}
pub fn rfc3339_micros(t:OffsetDateTime)->String{
    let t=t.to_offset(time::UtcOffset::UTC);
    format!("{}.{:06}Z",prefix(t),t.microsecond())
}
pub fn parse(s:&str)->Result<OffsetDateTime,time::error::Parse>{
    OffsetDateTime::parse(s,&Rfc3339)
}
pub fn retention_until(t:OffsetDateTime,days:i64)->Result<String,&'static str>{
    if !(1..=36500).contains(&days){return Err("Invalid retention days")}
    let until=t.checked_add(Duration::days(days)).ok_or("Retention date overflow")?
        .to_offset(time::UtcOffset::UTC);
    Ok(format!("{}Z",prefix(until)))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn persisted_wire_formats_and_s3_stamp_are_unchanged(){
        let t=parse("2026-12-03T08:09:10.123456789Z").unwrap();
        assert_eq!(s3_day(t),"20261203");
        assert_eq!(s3_stamp(t),"20261203T080910Z");
        assert_eq!(compact_micros(t),"20261203T080910123456Z");
        assert_eq!(rfc3339_micros(t),"2026-12-03T08:09:10.123456Z");
        assert_eq!(rfc3339_auto(t),"2026-12-03T08:09:10.123456789+00:00");
        assert_eq!(rfc3339_auto(parse("2026-12-03T08:09:10.123Z").unwrap()),"2026-12-03T08:09:10.123+00:00");
        assert_eq!(rfc3339_auto(parse("2026-12-03T08:09:10Z").unwrap()),"2026-12-03T08:09:10+00:00");
    }
    #[test]fn retention_compares_instants_and_handles_calendar_boundaries(){
        assert_eq!(parse("2026-12-03T09:00:00+01:00").unwrap(),parse("2026-12-03T08:00:00Z").unwrap());
        assert_eq!(retention_until(parse("2028-02-28T23:59:59.999Z").unwrap(),1).unwrap(),"2028-02-29T23:59:59Z");
        assert!(parse("2026-02-30T12:00:00Z").is_err());
        assert!(retention_until(now(),0).is_err());
        assert!(retention_until(now(),i64::MAX).is_err());
    }
}
