use std::io::Write;
use diesel::{AsExpression, FromSqlRow};
use diesel::deserialize::FromSql;
use diesel::pg::{Pg, PgValue};
use crate::{DbResult, FarmDB};
use crate::schema::{farm_admins, farm_codes, farm_locations, farm_shop_types, farms, geolocations, opening_hours, shop_types};
use diesel::prelude::*;
use diesel::serialize::{IsNull, Output, ToSql};
use diesel::sql_types::VarChar;
use uuid::Uuid;
use crate::user::{FarmAdmin, User};

#[derive(Debug, FromSqlRow, PartialEq, Eq, Clone, AsExpression)]
#[diesel(sql_type = VarChar)]
pub struct FarmCode {
    code: String,
}

impl FarmCode {
    pub fn new(mut code: String) -> Result<Self, String> {
        if code.len() != 4 {
            Err(format!("Farm code length must be 4. Got {}", code.len()))?;
        }
        if !code.chars().all(char::is_alphabetic) {
            Err(format!("Farm code can only contain letters but got {}", code))?;
        }
        code.make_ascii_uppercase();
        Ok(Self { code })
    }

    pub fn code(&self) -> &str {
        &self.code
    }
}

impl ToSql<VarChar, Pg> for FarmCode {
    fn to_sql<'b>(&'b self, out: &mut Output<'b, '_, Pg>) -> diesel::serialize::Result {
        out.write_all(self.code.as_bytes())?;
        Ok(IsNull::No)
    }
}

impl FromSql<VarChar, Pg> for FarmCode {
    fn from_sql(bytes: PgValue<'_>) -> diesel::deserialize::Result<Self> {
        let code = String::from_utf8(bytes.as_bytes().to_vec())?;
        Ok(Self::new(code)?)
    }
}


#[derive(Queryable)]
#[diesel(table_name = farm_codes)]
pub struct FarmCodeEntity {
    id: FarmCode,
    farm_id: Option<i32>,
}

#[derive(Identifiable, Queryable, Selectable)]
pub struct Farm {
    pub id: i32,
    pub name: String,
    pub ext_id: Uuid,
    pub code: FarmCode,
}

#[derive(Insertable)]
#[diesel(table_name = farms)]
pub struct NewFarm {
    pub name: String,
    pub code: Option<FarmCode>,
}

#[derive(Identifiable, Queryable, Selectable)]
pub struct Geolocation {
    pub id: i32,
    pub lat: f32,
    pub lon: f32,
}

#[derive(Identifiable, Queryable, Associations)]
#[diesel(belongs_to(Geolocation, foreign_key = location_id))]
#[diesel(belongs_to(Farm))]
#[diesel(table_name = farm_locations)]
pub struct FarmLocation {
    pub id: i32,
    pub farm_id: i32,
    pub location_id: i32,
}

#[derive(Queryable, Selectable)]
pub struct ShopType {
    pub id: i32,
    pub name: String,
}

#[derive(Identifiable, Queryable, Associations)]
#[diesel(belongs_to(ShopType))]
#[diesel(belongs_to(Farm))]
#[diesel(table_name = farm_shop_types)]
pub struct FarmShopTypes {
    pub id: i32,
    pub shop_type_id: i32,
    pub farm_id: i32,
}

pub struct Contact {
    pub id: i32,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub address: Option<String>,
}

pub struct FullFarm {
    pub id: i32,
    pub name: String,
    pub lat: f32,
    pub lon: f32,
    pub code: FarmCode,
    pub ext_id: Uuid,
    pub shop_types: Vec<ShopType>,
    pub opening_hours: Vec<OpeningHours>
}

#[derive(Identifiable, Queryable, Selectable, Associations)]
#[diesel(check_for_backend())]
#[diesel(belongs_to(Farm))]
#[diesel(table_name = opening_hours)]
pub struct OpeningHours {
    pub id: i32,
    pub farm_id: i32,
    pub weekday: i32,
    pub open: chrono::NaiveTime,
    pub close: chrono::NaiveTime,
}

#[derive(Insertable)]
#[diesel(table_name = farm_admins)]
pub struct NewFarmAdmin {
    pub user_id: i32,
    pub farm_id: i32,
}

pub async fn list_farms(db: &FarmDB) -> DbResult<Vec<Farm>> {
    let farms = db.run(move |conn| {
        farms::table.select(Farm::as_select()).load(conn)
    }).await?;
    Ok(farms)
}

pub async fn get_farms_near(db: &FarmDB, lat: f32, lon: f32, radius: f32) -> DbResult<Vec<Farm>> {
    db.run(move |conn| {
        let f = farms::table
            .inner_join(farm_locations::table)
            .inner_join(geolocations::table.on(farm_locations::location_id.eq(geolocations::id)))
            .filter(geolocations::lat.between(lat-radius, lat+radius))
            .filter(geolocations::lon.between(lon-radius, lon+radius))
            .select(Farm::as_select())
            .load::<Farm>(conn)?;
        Ok(f)
    }).await
}

pub async fn get_farms_owned_by(db: &FarmDB, user: &User) -> DbResult<Vec<Farm>> {
    let user_id = user.id;
    db.run(move |conn| {
        let f = farms::table
            .inner_join(farm_admins::table.on(farm_admins::user_id.eq(user_id)))
            .select(Farm::as_select())
            .load::<Farm>(conn)?;
        Ok(f)
    }).await
}

pub async fn id_from_ext_id(db: &FarmDB, ext_id: Uuid) -> DbResult<Option<i32>> {
    db.run(move |conn| {
        let id: Option<i32> = farms::table
            .select(farms::id)
            .filter(farms::ext_id.eq(ext_id))
            .first(conn)
            .optional()?;
        Ok(id)
    }).await
}

pub async fn id_from_code(db: &FarmDB, code: FarmCode) -> DbResult<Option<i32>> {
    db.run(move |conn| {
        let id = farms::table
            .select(farms::id)
            .filter(farms::code.eq(code))
            .first(conn)
            .optional()?;
        Ok(id)
    }).await
}

pub async fn load_full_farm(db: &FarmDB, farm_id: i32) -> DbResult<Option<FullFarm>> {
    db.run(move |conn| {
        farms::table
            .select(Farm::as_select())
            .find(farm_id)
            .first(conn)
            .optional()?.map(|farm| {
            let location = FarmLocation::belonging_to(&farm)
                .inner_join(geolocations::table)
                .select(Geolocation::as_select())
                .get_result(conn)?;
            let shop_types = FarmShopTypes::belonging_to(&farm)
                .inner_join(shop_types::table)
                .select(ShopType::as_select())
                .load(conn)?;
            let hours: Vec<OpeningHours> = OpeningHours::belonging_to(&farm)
                .select(OpeningHours::as_select())
                .load(conn)?;

            Ok(Some(FullFarm {
                id: farm_id,
                name: farm.name,
                ext_id: farm.ext_id,
                code: farm.code,
                lat: location.lat,
                lon: location.lon,
                shop_types,
                opening_hours: hours,
            }))
        }).unwrap_or(Ok(None))
    }).await
}

pub async fn create_farm(db: &FarmDB, owner: &User, new_farm: NewFarm) -> DbResult<Farm> {
    if new_farm.code.is_some() {
        create_farm_with_code(db, owner, new_farm).await
    } else {
        create_farm_without_code(db, owner, new_farm).await
    }
}

async fn create_farm_with_code(db: &FarmDB, owner: &User, new_farm: NewFarm) -> DbResult<Farm> {
    let owner_id = owner.id;
    db.run(move |conn| {
        let new_id: i32 = diesel::insert_into(farms::table)
            .values(new_farm)
            .returning(farms::id)
            .get_result(conn)?;
        let farm = farms::table
            .select(Farm::as_select())
            .find(new_id)
            .first(conn)
            .optional()?
            .expect("");
        let owner = NewFarmAdmin {
            user_id: owner_id,
            farm_id: farm.id,
        };
        diesel::insert_into(farm_admins::table)
            .values(owner)
            .execute(conn)?;
        Ok(farm)
    }).await
}

async fn create_farm_without_code(db: &FarmDB, owner: &User, mut new_farm: NewFarm) -> DbResult<Farm> {
    let owner_id = owner.id;
    db.run(move |conn| {
        let code: FarmCodeEntity = farm_codes::table
            .filter(farm_codes::farm_id.is_null())
            .order(farm_codes::id.asc())
            .for_update()
            .skip_locked()
            .first(conn)?;
        new_farm.code = Some(code.id.clone());
        let new_id: i32 = diesel::insert_into(farms::table)
            .values(new_farm)
            .returning(farms::id)
            .get_result(conn)?;
        diesel::update(farm_codes::table.find(code.id))
            .set((
                farm_codes::farm_id.eq(new_id),
                ))
            .execute(conn)?;
        let farm = farms::table
            .select(Farm::as_select())
            .find(new_id)
            .first(conn)
            .optional()?
            .expect("");
        let owner = NewFarmAdmin {
            user_id: owner_id,
            farm_id: farm.id,
        };
        diesel::insert_into(farm_admins::table)
            .values(owner)
            .execute(conn)?;
        Ok(farm)
    }).await
}

pub async fn delete_farm(db: &FarmDB, user_id: i32, farm_id: i32) -> DbResult<bool> {
    db.run(move |conn| {
        let owner = farm_admins::table.select(FarmAdmin::as_select())
            .filter(farm_admins::user_id.eq(user_id))
            .filter(farm_admins::farm_id.eq(farm_id))
            .first::<FarmAdmin>(conn)
            .optional()?;
        if let Some(owner) = owner {
            diesel::delete(farm_admins::table)
                .filter(farm_admins::id.eq(owner.id))
                .execute(conn)?;
            diesel::delete(farms::table)
                .filter(farms::id.eq(farm_id))
                .execute(conn)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }).await
}