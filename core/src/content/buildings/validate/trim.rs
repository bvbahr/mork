//! What a plan's trim has to keep to (C11): every look of a plan with trim says its colours and no other does, each is
//! a colour the content names, and the role of its window panes is one that every look gives a block.

use super::super::BuildingsContent;
use super::{ErrorBag, check_error};

pub(super) fn validate_trim(content: &BuildingsContent, errors: &mut ErrorBag) {
    let colours = &content.trim_colours;
    for (plan_name, plan) in &content.plans {
        for (look_name, look) in &plan.looks {
            let mut refuse = |why| errors.push(check_error("C11", plan_name, "static", "looks.trim", why));
            match (&plan.trim, &look.trim) {
                (Some(_), None) => refuse(format!("look '{look_name}' gives the plan's trim no colours")),
                (None, Some(_)) => refuse(format!("look '{look_name}' colours trim the plan does not have")),
                (None, None) => {}
                (Some(def), Some(trim)) => {
                    if let Some(role) = def.windows.as_ref().filter(|&role| !look.blocks.contains_key(role)) {
                        refuse(format!("look '{look_name}' has no block for '{role}', the role of the windows' panes"));
                    }
                    if let Some(name) = trim.colours().into_iter().find(|&name| !colours.contains_key(name)) {
                        refuse(format!("look '{look_name}' names the colour '{name}', which is not in trim_colours"));
                    }
                }
            }
        }
    }
}
