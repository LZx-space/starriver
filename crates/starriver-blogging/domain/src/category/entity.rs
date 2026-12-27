use derive_getters::{Dissolve, Getters};
use uuid::Uuid;

use crate::{
    category::value_object::{CategoryName, DisplayOrder, Position},
    shared_error::DomainError,
};

/// Aggregate Root
#[derive(Clone, Dissolve)]
#[dissolve(rename = "into_parts")]
pub struct CategoryList {
    categories: Vec<Category>,
}

impl CategoryList {
    const MAX_CATEGORY: usize = 20;

    /// 仓储重建：调用方保证数据已按 order 升序
    ///
    /// 由于是单例他只能使用所有category重建
    pub fn from_persisted(categories: Vec<Category>) -> Self {
        Self { categories }
    }

    pub fn add(&mut self, name: CategoryName, pos: Position) -> Result<Category, DomainError> {
        self.ensure_name_unique(&name, None)?;
        if self.categories.len() >= Self::MAX_CATEGORY {
            return Err(DomainError::CategoryLimitExceeded);
        }

        let to_idx = self.resolve_index(&pos)?;
        let category = Category::new(name); // 随后 resequence 时reorder
        self.categories.insert(to_idx, category);
        self.resequence();
        Ok(self.categories[to_idx].clone())
    }

    pub fn move_to(&mut self, id: Uuid, pos: Position) -> Result<(), DomainError> {
        let from = self.index_of(&id)?;
        // 两个校验都在修改之前：任何 Err 都不会留下被删掉的元素
        let raw = self.resolve_index(&pos)?;
        // raw 基于原序列；移除 from 后，原序列中位于其后的位置整体左移 1
        let to = if raw > from { raw - 1 } else { raw };

        let category = self.categories.remove(from);
        self.categories.insert(to, category);
        self.resequence();
        Ok(())
    }

    pub fn remove(&mut self, id: Uuid) -> Result<(), DomainError> {
        let idx = self.index_of(&id)?;
        self.categories.remove(idx);
        self.resequence();
        Ok(())
    }

    pub fn rename(&mut self, id: Uuid, name: CategoryName) -> Result<(), DomainError> {
        let idx = self.index_of(&id)?;
        self.ensure_name_unique(&name, Some(id))?;
        self.categories[idx].rename(name);
        Ok(())
    }

    /////////////////////////////////////////////////////////////////////////////////////

    fn resequence(&mut self) {
        for (i, c) in self.categories.iter_mut().enumerate() {
            c.set_order(DisplayOrder::from_persisted((i + 1) as i32));
        }
    }

    fn resolve_index(&self, pos: &Position) -> Result<usize, DomainError> {
        Ok(match pos {
            Position::Start => 0,
            Position::Before(id) => self.index_of(id)?,
            Position::After(id) => self.index_of(id)? + 1,
        })
    }

    /// `except`：重命名时排除自身，否则"改成自己现在的名字"会被误判为重复
    fn ensure_name_unique(
        &self,
        name: &CategoryName,
        except: Option<Uuid>,
    ) -> Result<(), DomainError> {
        let dup = self
            .categories
            .iter()
            .any(|c| c.name() == name && except.is_none_or(|id| *c.id() != id));
        if dup {
            Err(DomainError::CategoryNameDuplicate)
        } else {
            Ok(())
        }
    }

    fn index_of(&self, id: &Uuid) -> Result<usize, DomainError> {
        self.categories
            .iter()
            .position(|c| c.id() == id)
            .ok_or(DomainError::CategoryNotFound(*id))
    }
}

#[derive(Clone, Getters, Dissolve, PartialEq, Eq)]
#[dissolve(rename = "into_parts")]
pub struct Category {
    id: Uuid,
    name: CategoryName,
    order: DisplayOrder,
}

impl Category {
    fn new(name: CategoryName) -> Self {
        Self {
            id: Uuid::now_v7(),
            name,
            order: DisplayOrder::default(),
        }
    }

    pub fn from_persisted(id: Uuid, name: String, order: i32) -> Self {
        let name = CategoryName::from_persisted(name);
        let order = DisplayOrder::from_persisted(order);
        Self { id, name, order }
    }

    fn rename(&mut self, name: CategoryName) {
        self.name = name;
    }

    fn set_order(&mut self, order: DisplayOrder) {
        self.order = order;
    }
}

#[cfg(test)]
mod move_to_tests {
    use super::*;

    fn fixture() -> (CategoryList, Vec<Uuid>) {
        let ids: Vec<Uuid> = (0..3).map(|_| Uuid::now_v7()).collect();
        let categories = ids
            .iter()
            .enumerate()
            .map(|(i, id)| Category::from_persisted(*id, format!("n{i}"), (i + 1) as i32))
            .collect();
        (CategoryList::from_persisted(categories), ids)
    }

    fn ids_of(list: &CategoryList) -> Vec<Uuid> {
        list.categories.iter().map(|c| *c.id()).collect()
    }

    fn orders_of(list: &CategoryList) -> Vec<i32> {
        list.categories
            .iter()
            .map(|c| c.order().into_inner())
            .collect()
    }

    #[test]
    fn move_to_start() {
        let (mut list, ids) = fixture();
        list.move_to(ids[2], Position::Start).unwrap();
        assert_eq!(ids_of(&list), vec![ids[2], ids[0], ids[1]]);
        assert_eq!(orders_of(&list), vec![1, 2, 3], "展示顺序需重排为 1..n");
    }

    #[test]
    fn move_after_last() {
        let (mut list, ids) = fixture();
        list.move_to(ids[0], Position::After(ids[2])).unwrap();
        assert_eq!(ids_of(&list), vec![ids[1], ids[2], ids[0]]);
    }

    #[test]
    fn move_before_is_noop_when_already_there() {
        let (mut list, ids) = fixture();
        list.move_to(ids[1], Position::Before(ids[2])).unwrap();
        assert_eq!(ids_of(&list), ids);
    }

    #[test]
    fn self_anchor_is_noop() {
        let (mut list, ids) = fixture();
        list.move_to(ids[1], Position::After(ids[1])).unwrap();
        assert_eq!(ids_of(&list), ids);
        list.move_to(ids[1], Position::Before(ids[1])).unwrap();
        assert_eq!(ids_of(&list), ids);
    }

    #[test]
    fn unknown_anchor_fails_without_mutating() {
        let (mut list, ids) = fixture();
        let result = list.move_to(ids[0], Position::Before(Uuid::now_v7()));
        assert!(result.is_err());
        assert_eq!(ids_of(&list), ids, "失败的 move 不得改变聚合");
    }
}
